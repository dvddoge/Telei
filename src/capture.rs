use anyhow::{Context, Result, ensure};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use windows::{
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Foundation::{HWND, LPARAM, RECT},
        Graphics::Dwm::*,
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, IDXGIDevice},
            Gdi::*,
        },
        System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, Interface},
};
mod scaler;
pub(crate) use scaler::{D3dManager, GpuTexture};
use scaler::{Nv12Converter, Scaler};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub handle: isize,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}
pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn collect(m: HMONITOR, _: HDC, r: *mut RECT, data: LPARAM) -> BOOL {
        // EnumDisplayMonitors only invokes this callback synchronously.
        let list = unsafe { &mut *(data.0 as *mut Vec<Display>) };
        let r = unsafe { *r };
        list.push(Display {
            handle: m.0 as isize,
            x: r.left,
            y: r.top,
            w: (r.right - r.left) as u32,
            h: (r.bottom - r.top) as u32,
        });
        BOOL(1)
    }
    let mut list = Vec::<Display>::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut list as *mut _ as isize),
        );
    }
    list.sort_by_key(|m| (m.x != 0 || m.y != 0, m.x, m.y));
    list
}

/// A window is selected by native identity, never by its position in the list.
/// Preview and broadcast share the same capture item even if the HWND is recycled.
#[derive(Clone)]
pub struct Window {
    handle: isize,
    pid: u32,
    thread: u32,
    closed: Arc<AtomicBool>,
    pub title: String,
    w: u32,
    h: u32,
}

impl Window {
    pub fn identity(&self) -> (isize, u32, u32) {
        (self.handle, self.pid, self.thread)
    }

    fn check(&self) -> Result<()> {
        let hwnd = HWND(self.handle as _);
        let mut pid = 0;
        unsafe {
            let thread = GetWindowThreadProcessId(hwnd, Some(&mut pid));
            ensure!(
                !self.closed.load(Ordering::Acquire)
                    && thread == self.thread
                    && pid == self.pid
                    && IsWindowVisible(hwnd).as_bool(),
                "A janela foi fechada ou ocultada. Selecione outra fonte."
            );
            ensure!(
                !IsIconic(hwnd).as_bool(),
                "Janela minimizada. Restaure-a e abra a prévia novamente."
            );
        }
        Ok(())
    }

    fn bind(&self, factory: &IGraphicsCaptureItemInterop) -> Result<GraphicsCaptureItem> {
        self.check()?;
        let item: GraphicsCaptureItem = unsafe {
            factory
                .CreateForWindow(HWND(self.handle as _))
                .context("O Windows não permite capturar esta janela")?
        };
        self.check()?;
        Ok(item)
    }
}

#[derive(Clone)]
pub enum Target {
    Monitor(Display),
    Window(Window),
}

impl From<Display> for Target {
    fn from(d: Display) -> Self {
        Self::Monitor(d)
    }
}

impl Target {
    pub fn monitor(&self) -> Option<Display> {
        match self {
            Self::Monitor(d) => Some(*d),
            Self::Window(_) => None,
        }
    }
    pub fn same_source(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Monitor(a), Self::Monitor(b)) => a.handle == b.handle,
            (Self::Window(a), Self::Window(b)) => a.identity() == b.identity(),
            _ => false,
        }
    }
    pub fn size(&self) -> (u32, u32) {
        match self {
            Self::Monitor(d) => (d.w, d.h),
            Self::Window(w) => (w.w, w.h),
        }
    }
    pub fn dimensions(&self, limit: u32) -> (u32, u32) {
        let (w, h) = self.size();
        dimensions(w, h, limit)
    }
    pub fn check(&self) -> Result<()> {
        match self {
            Self::Monitor(d) => {
                ensure!(displays().contains(d), "Monitor desconectado ou alterado.")
            }
            Self::Window(w) => w.check()?,
        }
        Ok(())
    }
}

pub fn targets() -> Vec<Target> {
    let mut list: Vec<_> = displays().into_iter().map(Target::Monitor).collect();
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
        if let Some(w) = describe(hwnd) {
            unsafe {
                (&mut *(data.0 as *mut Vec<Target>)).push(Target::Window(w));
            }
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

fn describe(hwnd: HWND) -> Option<Window> {
    unsafe {
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0
            || thread == 0
            || pid == std::process::id()
            || !IsWindowVisible(hwnd).as_bool()
            || IsIconic(hwnd).as_bool()
            || hwnd == GetShellWindow()
            || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0)
                != 0
        {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            size_of::<u32>() as u32,
        );
        let mut affinity = 0;
        if cloaked != 0 || (GetWindowDisplayAffinity(hwnd, &mut affinity).is_ok() && affinity != 0)
        {
            return None;
        }
        let mut text = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut text);
        if len <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&text[..len as usize])
            .trim()
            .to_string();
        let mut rect = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut rect as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
        .is_err()
        {
            GetWindowRect(hwnd, &mut rect).ok()?;
        }
        let (w, h) = (
            rect.right.checked_sub(rect.left)?,
            rect.bottom.checked_sub(rect.top)?,
        );
        if title.is_empty() || w < 64 || h < 64 {
            return None;
        }
        Some(Window {
            handle: hwnd.0 as isize,
            pid,
            thread,
            title,
            w: w as u32,
            h: h as u32,
            closed: Default::default(),
        })
    }
}

impl Display {
    pub fn dimensions(self, limit: u32) -> (u32, u32) {
        dimensions(self.w, self.h, limit)
    }
}

fn dimensions(w: u32, h: u32, limit: u32) -> (u32, u32) {
    let factor = (limit as f64 / w.min(h).max(1) as f64)
        .min(2560. / w.max(h).max(1) as f64)
        .min((2560. * 1440. / (w as f64 * h as f64)).sqrt())
        .min(1.);
    (
        (w as f64 * factor).round() as u32 & !1,
        (h as f64 * factor).round() as u32 & !1,
    )
}

pub(crate) enum Captured {
    None,
    Gpu(Arc<GpuTexture>),
    Cpu,
}

pub struct Capture {
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    item: GraphicsCaptureItem,
    closed_token: Option<i64>,
    staging: ID3D11Texture2D,
    ctx: ID3D11DeviceContext,
    target: Target,
    runtime: IDirect3DDevice,
    device: ID3D11Device,
    manager: Option<D3dManager>,
    size: (u32, u32),
    scaler: Option<Scaler>,
    nv12: Option<Nv12Converter>,
    preview_scaler: Option<Scaler>,
    preview_buf: Vec<u8>,
    light_scaler: Option<Scaler>,
    cpu_scaling: bool,
    nv12_failed: bool,
}
impl Drop for Capture {
    fn drop(&mut self) {
        if let Some(token) = self.closed_token.take() {
            let _ = self.item.RemoveClosed(token);
        }
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
impl Capture {
    pub fn new(target: Target) -> Result<Self> {
        target.check()?;
        unsafe {
            let (dev, ctx) = graphics_device()?;
            let dx: IDXGIDevice = dev.cast()?;
            let runtime: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dx)?.cast()?;
            let factory: IGraphicsCaptureItemInterop =
                windows::core::factory::<GraphicsCaptureItem, _>()?;
            let item: GraphicsCaptureItem = match &target {
                Target::Monitor(d) => factory.CreateForMonitor(HMONITOR(d.handle as _))?,
                Target::Window(w) => w.bind(&factory)?,
            };
            let closed_token = if let Target::Window(w) = &target {
                let closed = w.closed.clone();
                Some(
                    item.Closed(&windows::Foundation::TypedEventHandler::new(move |_, _| {
                        closed.store(true, Ordering::Release);
                        Ok(())
                    }))?,
                )
            } else {
                None
            };
            let size = item.Size().context("Tamanho da fonte")?;
            let native = (size.Width as u32, size.Height as u32);
            ensure!(
                size.Width > 0 && size.Height > 0,
                "Fonte sem imagem disponível."
            );
            if let Target::Monitor(screen) = &target {
                ensure!(
                    native == (screen.w, screen.h),
                    "A resolução do monitor mudou"
                );
            }
            let staging = Self::staging_texture(&dev, native)?;
            let manager = D3dManager::new(&dev).ok();
            let (pool, session) = Self::start(&runtime, &item)?;
            Ok(Self {
                item,
                closed_token,
                target,
                runtime,
                device: dev,
                manager,
                size: native,
                session,
                pool,
                ctx,
                staging,
                scaler: None,
                nv12: None,
                preview_scaler: None,
                preview_buf: Vec::new(),
                light_scaler: None,
                cpu_scaling: false,
                nv12_failed: false,
            })
        }
    }

    fn staging_texture(dev: &ID3D11Device, (w, h): (u32, u32)) -> Result<ID3D11Texture2D> {
        let mut texture = None;
        unsafe {
            dev.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_STAGING,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut texture),
            )?;
        }
        texture.context("Falha ao preparar a captura")
    }

    fn start(
        runtime: &IDirect3DDevice,
        item: &GraphicsCaptureItem,
    ) -> Result<(Direct3D11CaptureFramePool, GraphicsCaptureSession)> {
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            runtime,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            item.Size()?,
        )?;
        let session = pool
            .CreateCaptureSession(item)
            .context("Sessão de captura")?;
        session.SetIsCursorCaptureEnabled(true)?;
        let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: 0 });
        session.StartCapture().context("Início da captura")?;
        Ok((pool, session))
    }

    /// Windows may only deliver a frame when content changes. Ask the same
    /// capture item for a fresh initial frame, never rebind a recycled HWND.
    pub(crate) fn refresh(&mut self) -> Result<()> {
        self.target.check()?;
        // Close the old pool before starting a new one. Overlapping sessions
        // on a single item can race the Windows Closed callback.
        self.session.Close()?;
        self.pool.Close()?;
        self.target.check()?;
        let (pool, session) = Self::start(&self.runtime, &self.item)?;
        self.pool = pool;
        self.session = session;
        Ok(())
    }

    pub(crate) fn device_manager(&self) -> Option<D3dManager> {
        self.manager.clone()
    }

    pub fn read(&mut self, width: u32, height: u32, buf: &mut Vec<u8>) -> Result<bool> {
        let mut preview = None;
        Ok(matches!(
            self.capture_frame(width, height, false, None, &mut preview, None, buf)?,
            Captured::Cpu
        ))
    }

    /// Zero-copy GPU capture when available: converts BGRA→NV12 directly in VRAM
    /// without stalling on a full-resolution PCIe readback. Only downscales a
    /// small preview or light stream when explicitly requested.
    pub(crate) fn read_gpu(
        &mut self,
        width: u32,
        height: u32,
        allow_gpu: bool,
        want_preview: Option<u32>,
        preview: &mut Option<Arc<eframe::egui::ColorImage>>,
        light: Option<((u32, u32), &mut Vec<u8>)>,
        fallback_bgra: &mut Vec<u8>,
    ) -> Result<Captured> {
        self.capture_frame(
            width,
            height,
            allow_gpu,
            want_preview,
            preview,
            light,
            fallback_bgra,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn capture_frame(
        &mut self,
        width: u32,
        height: u32,
        allow_gpu: bool,
        want_preview: Option<u32>,
        preview: &mut Option<Arc<eframe::egui::ColorImage>>,
        mut light: Option<((u32, u32), &mut Vec<u8>)>,
        buf: &mut Vec<u8>,
    ) -> Result<Captured> {
        if let Target::Window(w) = &self.target {
            w.check()?;
        }
        let Ok(mut frame) = self.pool.TryGetNextFrame() else {
            return Ok(Captured::None);
        };
        if let Ok(newer) = self.pool.TryGetNextFrame() {
            frame = newer;
        }
        let size = frame.ContentSize()?;
        let (w, h) = (size.Width as u32, size.Height as u32);
        if (w, h) != self.size {
            ensure!(
                matches!(self.target, Target::Window(_)),
                "A tela mudou de tamanho. Reinicie a transmissão."
            );
            ensure!(
                size.Width > 0 && size.Height > 0,
                "A janela não está visível."
            );
            // Release the old frame before reallocating the pool. Never copy its uninitialized margins.
            frame.Close()?;
            drop(frame);
            self.pool.Recreate(
                &self.runtime,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                size,
            )?;
            self.staging = Self::staging_texture(&self.device, (w, h))?;
            self.nv12 = None;
            self.preview_scaler = None;
            self.light_scaler = None;
            self.size = (w, h);
            buf.clear();
            return Ok(Captured::None);
        }
        let surface: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
        unsafe {
            let tex: ID3D11Texture2D = surface.GetInterface()?;
            let mut desc = Default::default();
            tex.GetDesc(&mut desc);
            ensure!(desc.Format == DXGI_FORMAT_B8G8R8A8_UNORM);
            if (desc.Width, desc.Height) != (w, h) {
                // Rendered before Recreate took effect: the new content size on
                // an old texture. Drop it, the next frame or refresh has it all.
                frame.Close()?;
                buf.clear();
                return Ok(Captured::None);
            }
            if allow_gpu
                && !self.nv12_failed
                && let Some(nv12) = self.convert_nv12(&tex, (width, height))
            {
                if let Some(wide) = want_preview {
                    *preview = self.make_preview(&tex, (width, height), wide);
                }
                if let Some((to, out)) = light.as_mut() {
                    out.resize((to.0 * to.1 * 4) as usize, 0);
                    if !self.scale_with(&tex, *to, out, true) {
                        out.clear();
                    }
                }
                frame.Close()?;
                return Ok(Captured::Gpu(nv12));
            }
            buf.resize((width * height * 4) as usize, 0);
            if (width, height) != (w, h) && self.scale(&tex, (width, height), buf) {
                frame.Close()?;
                return Ok(Captured::Cpu);
            }
            self.ctx.CopyResource(&self.staging, &tex);
            frame.Close()?;
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let stride = mapped.RowPitch as usize;
            // Staging texture is exclusively mapped until the matching Unmap below.
            let src = std::slice::from_raw_parts(mapped.pData.cast::<u8>(), stride * h as usize);
            if width == w && height == h {
                for (row, out) in src
                    .chunks_exact(stride)
                    .zip(buf.chunks_exact_mut(width as usize * 4))
                {
                    out.copy_from_slice(&row[..out.len()]);
                }
            } else {
                resize(src, w, h, stride, buf, width, height);
            }
            self.ctx.Unmap(&self.staging, 0);
        }
        Ok(Captured::Cpu)
    }

    fn convert_nv12(&mut self, frame: &ID3D11Texture2D, to: (u32, u32)) -> Option<Arc<GpuTexture>> {
        let mut conv = match self.nv12.take() {
            Some(c) if c.fits(self.size, to) => c,
            _ => match Nv12Converter::new(&self.device, &self.ctx, self.size, to) {
                Ok(c) => c,
                Err(_) => {
                    self.nv12_failed = true;
                    return None;
                }
            },
        };
        match conv.convert(frame) {
            Ok(tex) => {
                self.nv12 = Some(conv);
                Some(tex)
            }
            Err(_) => {
                self.nv12_failed = true;
                None
            }
        }
    }

    fn make_preview(
        &mut self,
        frame: &ID3D11Texture2D,
        (w, h): (u32, u32),
        limit: u32,
    ) -> Option<Arc<eframe::egui::ColorImage>> {
        let pw = w.min(limit).max(2) & !1;
        let ph = (h * pw / w.max(1)).max(2) & !1;
        self.preview_buf.resize((pw * ph * 4) as usize, 0);
        let mut buf = std::mem::take(&mut self.preview_buf);
        let ok = self.scale_with(frame, (pw, ph), &mut buf, false);
        let img = ok.then(|| {
            let pixels = buf
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| eframe::egui::Color32::from_rgb(p[2], p[1], p[0]))
                .collect();
            Arc::new(eframe::egui::ColorImage::new(
                [pw as usize, ph as usize],
                pixels,
            ))
        });
        self.preview_buf = buf;
        img
    }

    fn scale_with(&mut self, frame: &ID3D11Texture2D, to: (u32, u32), out: &mut [u8], light: bool) -> bool {
        if self.cpu_scaling {
            return false;
        }
        let slot = if light {
            &mut self.light_scaler
        } else {
            &mut self.preview_scaler
        };
        let result = match slot.take() {
            Some(scaler) if scaler.fits(self.size, to) => Ok(scaler),
            _ => Scaler::new(&self.device, &self.ctx, self.size, to),
        }
        .and_then(|scaler| {
            scaler.run(frame, out)?;
            Ok(scaler)
        });
        match result {
            Ok(scaler) => {
                *slot = Some(scaler);
                true
            }
            Err(_) => false,
        }
    }

    /// Shrink on the GPU so only the output pixels cross to RAM. A driver
    /// that refuses once keeps the CPU path for the rest of this capture.
    fn scale(&mut self, frame: &ID3D11Texture2D, to: (u32, u32), out: &mut [u8]) -> bool {
        if self.cpu_scaling {
            return false;
        }
        let result = match self.scaler.take() {
            Some(scaler) if scaler.fits(self.size, to) => Ok(scaler),
            _ => Scaler::new(&self.device, &self.ctx, self.size, to),
        }
        .and_then(|scaler| {
            scaler.run(frame, out)?;
            Ok(scaler)
        });
        match result {
            Ok(scaler) => self.scaler = Some(scaler),
            Err(_error) => {
                #[cfg(test)]
                eprintln!("Escala na GPU indisponível, alternando para CPU: {_error:#}");
                self.cpu_scaling = true;
            }
        }
        !self.cpu_scaling
    }
}

fn graphics_device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let create = |flags| {
        let (mut dev, mut ctx) = (None, None);
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                flags,
                None,
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            )
        }
        .map(|_| dev.zip(ctx))
    };
    // Some adapters have no video engine. Capture still works there.
    let (dev, ctx) = create(D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT)
        .or_else(|_| create(D3D11_CREATE_DEVICE_BGRA_SUPPORT))?
        .context("Direct3D indisponível")?;
    unsafe {
        if let Ok(mt) = dev.cast::<ID3D11Multithread>() {
            let _ = mt.SetMultithreadProtected(true);
        }
    }
    Ok((dev, ctx))
}

/// Centered rectangle that keeps the source proportions, as (x, y, w, h).
fn fit(w: u32, h: u32, tw: u32, th: u32) -> (u32, u32, u32, u32) {
    let scale = (tw as f64 / w as f64).min(th as f64 / h as f64);
    let cw = ((w as f64 * scale).round() as u32).clamp(1, tw);
    let ch = ((h as f64 * scale).round() as u32).clamp(1, th);
    ((tw - cw) / 2, (th - ch) / 2, cw, ch)
}

pub(crate) fn resize(src: &[u8], w: u32, h: u32, pitch: usize, out: &mut [u8], tw: u32, th: u32) {
    fn coord(i: u32, src: u32, dst: u32) -> (usize, usize, u32) {
        let n = ((2 * i + 1) as u64 * src as u64 * 128 / dst as u64).saturating_sub(128) as u32;
        (
            (n / 256) as usize,
            (n / 256 + 1).min(src - 1) as usize,
            n % 256,
        )
    }
    // Keep the negotiated H.264 canvas fixed when a window changes aspect ratio.
    let (left, top, cw, ch) = fit(w, h, tw, th);
    let (left, top) = (left as usize, top as usize);
    if (cw, ch) != (tw, th) {
        for pixel in out.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&[0, 0, 0, 255]);
        }
    }
    let cols: Vec<_> = (0..cw).map(|i| coord(i, w, cw)).collect();
    for (y, row) in out
        .chunks_exact_mut(tw as usize * 4)
        .skip(top)
        .take(ch as usize)
        .enumerate()
    {
        let row = &mut row[left * 4..];
        let (a, b, t) = coord(y as u32, h, ch);
        let top = &src[a * pitch..];
        let bottom = &src[b * pitch..];
        for (px, &(l, r, u)) in row.as_chunks_mut::<4>().0.iter_mut().zip(&cols) {
            for i in 0..3 {
                let blend = |v: &[u8]| v[l * 4 + i] as u32 * (256 - u) + v[r * 4 + i] as u32 * u;
                px[i] = ((blend(top) * (256 - t) + blend(bottom) * t) >> 16) as u8;
            }
            px[3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_sources_obey_the_encoder_pixel_budget() {
        let d = Display {
            handle: 0,
            x: 0,
            y: 0,
            w: 3000,
            h: 3000,
        };
        let (w, h) = d.dimensions(2560);
        assert_eq!(w, h);
        assert!(w * h <= 2560 * 1440);
    }

    #[test]
    fn changing_window_shape_preserves_aspect_and_clears_old_pixels() {
        let src = [17, 33, 55, 255].repeat(8);
        let mut dst = vec![99; 4 * 4 * 4];
        resize(&src, 4, 2, 16, &mut dst, 4, 4);
        assert_eq!(&dst[0..4], &[0, 0, 0, 255]);
        assert_eq!(&dst[16..20], &[17, 33, 55, 255]);
        assert_eq!(&dst[60..64], &[0, 0, 0, 255]);
        resize(&src, 2, 4, 8, &mut dst, 4, 4);
        assert_eq!(&dst[16..20], &[0, 0, 0, 255]);
        assert_eq!(&dst[20..24], &[17, 33, 55, 255]);
    }
}
