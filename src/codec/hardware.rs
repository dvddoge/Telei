//! System H.264 MFTs are asynchronous. Keep one input in flight and
//! require low-delay Annex B output so a lagging driver can fall back safely.
use super::*;
use std::time::{Duration, Instant};

pub(super) struct Hardware {
    activation: IMFActivate,
    events: IMFMediaEventGenerator,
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
    pub(super) fn wait(&mut self, input: bool) -> Result<()> {
        if input && self.inputs > 0 {
            self.inputs -= 1;
            return Ok(());
        }
        let start = Instant::now();
        loop {
            ensure!(
                start.elapsed() < Duration::from_millis(150),
                "Tempo excedido na GPU"
            );
            unsafe {
                let event = match self.events.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                    Ok(ev) => ev,
                    Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => {
                        std::thread::sleep(Duration::from_micros(400));
                        continue;
                    }
                    Err(e) => return Err(e.into()),
                };
                event.GetStatus()?.ok()?;
                let kind = event.GetType()?;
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
}

impl Codec {
    pub fn encoder(f: Format) -> Result<Self> {
        f.validate()?;
        Self::hardware_encoder(f).or_else(|_| Self::new(f, true))
    }
    pub fn using_gpu(&self) -> bool {
        self.hardware.is_some()
    }
    fn hardware_encoder(f: Format) -> Result<Self> {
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
                Some(&kind(MFVideoFormat_H264)),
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
                    mft.GetAttributes()?
                        .SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
                    Ok(mft.cast()?)
                };
                let Ok(events) = prepare() else {
                    let _ = activation.ShutdownObject();
                    continue;
                };
                let hw = Hardware {
                    activation,
                    events,
                    inputs: 0,
                };
                if let Ok(codec) = Self::configure(f, true, mft, Some(hw)) {
                    return Ok(codec);
                }
            }
        }
        bail!("Sem codificador de baixa latência na GPU")
    }
}

impl Codec {
    pub(crate) fn decoder(f: Format) -> Result<Self> {
        f.validate()?;
        #[cfg(test)]
        if std::env::var_os("TELEI_SOFTWARE").is_some() {
            return Self::new(f, false);
        }
        Self::dxva_decoder(f).or_else(|_| Self::new(f, false))
    }
    fn dxva_decoder(f: Format) -> Result<Self> {
        use windows::Win32::Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*};
        unsafe {
            let mft: IMFTransform =
                CoCreateInstance(&CLSID_MSH264DecoderMFT, None, CLSCTX_INPROC_SERVER)?;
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
            let mut codec = Self::configure(f, false, mft, None)?;
            codec.dxva = Some(manager);
            Ok(codec)
        }
    }
}
