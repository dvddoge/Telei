//! System H.264 MFTs are asynchronous. Keep one input in flight and
//! require low-delay Annex B output so a lagging driver can fall back safely.
use super::*;
use std::sync::mpsc;

pub(super) struct Hardware {
    activation: IMFActivate,
    events: mpsc::Receiver<windows::core::Result<u32>>,
    inputs: u32,
}
impl Drop for Hardware {
    fn drop(&mut self) {
        unsafe {
            let _ = self.activation.ShutdownObject();
        }
    }
}
impl Hardware {
    fn new(activation: IMFActivate, events: IMFMediaEventGenerator) -> Self {
        let (tx, rx) = mpsc::channel();
        // Both threads live in COM's process-wide MTA, so transferring one owned
        // COM reference to the blocking event pump is valid and avoids timer polling.
        let raw = events.into_raw() as usize;
        std::thread::spawn(move || unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let generator = IMFMediaEventGenerator::from_raw(raw as *mut _);
            loop {
                let next = generator
                    .GetEvent(MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS(0))
                    .and_then(|event| {
                        event.GetStatus()?.ok()?;
                        event.GetType()
                    });
                let stop = next.is_err();
                if tx.send(next).is_err() || stop {
                    break;
                }
            }
            drop(generator);
            if com {
                CoUninitialize();
            }
        });
        Self {
            activation,
            events: rx,
            inputs: 0,
        }
    }

    pub(super) fn wait(&mut self, input: bool) -> Result<()> {
        if input && self.inputs > 0 {
            self.inputs -= 1;
            return Ok(());
        }
        let deadline = Instant::now() + Duration::from_millis(150);
        loop {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                bail!("Tempo excedido na GPU");
            };
            let kind = match self.events.recv_timeout(left) {
                Ok(event) => event?,
                Err(mpsc::RecvTimeoutError::Timeout) => bail!("Tempo excedido na GPU"),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    bail!("Fila de eventos da GPU encerrada")
                }
            };
            if kind == METransformNeedInput.0 as u32 {
                if input {
                    return Ok(());
                }
                self.inputs += 1;
            } else if kind == METransformHaveOutput.0 as u32 {
                ensure!(!input, "Saída H.264 fora de ordem");
                return Ok(());
            }
        }
    }
}

impl Codec {
    pub fn encoder(f: Format) -> Result<Self> {
        f.validate()?;
        Self::hardware_encoder(f, Kind::H264, None).or_else(|_| Self::new(f, true))
    }
    pub(crate) fn encoder_of(f: Format, kind: Kind) -> Result<Self> {
        match kind {
            Kind::H264 => Self::encoder(f),
            Kind::Av1 => {
                f.validate()?;
                Self::hardware_encoder(f, kind, None)
            }
        }
    }
    /// Opens a D3D11-aware hardware encoder bound to the capture device so NV12
    /// textures stay in VRAM without crossing PCIe.
    pub(crate) fn encoder_d3d11(
        f: Format,
        kind: Kind,
        manager: &crate::capture::D3dManager,
    ) -> Result<Self> {
        f.validate()?;
        Self::hardware_encoder(f, kind, Some(manager))
    }
    pub(crate) fn accepts_surface(&self) -> bool {
        self.d3d_input.is_some()
    }
    pub(crate) fn decoding_on_gpu(&self) -> bool {
        self.dxva.is_some()
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn using_gpu(&self) -> bool {
        self.hardware.is_some()
    }
    fn hardware_encoder(
        f: Format,
        codec: Kind,
        d3d: Option<&crate::capture::D3dManager>,
    ) -> Result<Self> {
        unsafe {
            let mut list = std::ptr::null_mut();
            let mut count = 0;
            let kind = |subtype| MFT_REGISTER_TYPE_INFO {
                guidMajorType: MFMediaType_Video,
                guidSubtype: subtype,
            };
            MFTEnumEx(
                MFT_CATEGORY_VIDEO_ENCODER,
                MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER,
                Some(&kind(MFVideoFormat_NV12)),
                Some(&kind(codec.subtype())),
                &mut list,
                &mut count,
            )?;
            let drivers: Vec<_> = (0..count as usize)
                .filter_map(|i| list.add(i).read())
                .collect();
            CoTaskMemFree(Some(list.cast()));
            for activation in drivers {
                let Ok(mft) = activation.ActivateObject::<IMFTransform>() else {
                    continue;
                };
                let prepare = || -> Result<IMFMediaEventGenerator> {
                    let attrs = mft.GetAttributes()?;
                    attrs.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
                    if let Some(manager) = d3d {
                        ensure!(attrs.GetUINT32(&MF_SA_D3D11_AWARE)? != 0);
                        mft.ProcessMessage(
                            MFT_MESSAGE_SET_D3D_MANAGER,
                            manager.raw().as_raw() as usize,
                        )?;
                    }
                    Ok(mft.cast()?)
                };
                let Ok(events) = prepare() else {
                    let _ = activation.ShutdownObject();
                    continue;
                };
                let hw = Hardware::new(activation, events);
                if let Ok(mut codec) = Self::configure(f, codec, true, mft, Some(hw)) {
                    codec.d3d_input = d3d.cloned();
                    return Ok(codec);
                }
            }
        }
        bail!("Sem codificador de baixa latência na GPU")
    }
}

impl Codec {
    pub(crate) fn decoder(f: Format) -> Result<Self> {
        Self::decoder_of(f, Kind::H264)
    }
    pub(crate) fn decoder_of(f: Format, kind: Kind) -> Result<Self> {
        f.validate()?;
        #[cfg(test)]
        if std::env::var_os("TELEI_SOFTWARE").is_some() {
            return Self::software_decoder(f, kind);
        }
        Self::dxva_decoder(f, kind).or_else(|_| Self::software_decoder(f, kind))
    }
    pub(super) fn software_decoder(f: Format, kind: Kind) -> Result<Self> {
        match kind {
            Kind::H264 => Self::new(f, false),
            Kind::Av1 => Self::configure(f, kind, false, Self::av1_transform()?, None),
        }
    }
    fn av1_transform() -> Result<IMFTransform> {
        let input = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_AV1,
        };
        let mut list = std::ptr::null_mut();
        let mut count = 0;
        unsafe {
            MFTEnumEx(
                MFT_CATEGORY_VIDEO_DECODER,
                MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER,
                Some(&input),
                None,
                &mut list,
                &mut count,
            )?;
            let found: Vec<_> = (0..count as usize)
                .filter_map(|i| list.add(i).read())
                .collect();
            CoTaskMemFree(Some(list.cast()));
            found
                .iter()
                .find_map(|a| a.ActivateObject::<IMFTransform>().ok())
                .context("Decodificador AV1 não instalado")
        }
    }
    fn dxva_decoder(f: Format, kind: Kind) -> Result<Self> {
        use windows::Win32::Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*};
        unsafe {
            let mft: IMFTransform = match kind {
                Kind::H264 => {
                    CoCreateInstance(&CLSID_MSH264DecoderMFT, None, CLSCTX_INPROC_SERVER)?
                }
                Kind::Av1 => Self::av1_transform()?,
            };
            ensure!(mft.GetAttributes()?.GetUINT32(&MF_SA_D3D11_AWARE)? != 0);
            let mut device = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let device = device.context("Sem dispositivo D3D11")?;
            let _ = device
                .cast::<ID3D11Multithread>()?
                .SetMultithreadProtected(true);
            let mut token = 0;
            let mut manager = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.context("Sem gerenciador de vídeo")?;
            manager.ResetDevice(&device, token)?;
            mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize)?;
            let mut codec = Self::configure(f, kind, false, mft, None)?;
            codec.dxva = Some(manager);
            Ok(codec)
        }
    }
}
