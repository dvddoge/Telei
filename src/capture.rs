use anyhow::{Context, Result, ensure};
use windows::{
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Foundation::{LPARAM, RECT},
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, IDXGIDevice},
            Gdi::*,
        },
        System::WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop},
    },
    core::{BOOL, Interface},
};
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

impl Display {
    pub fn dimensions(self, limit: u32) -> (u32, u32) {
        let factor = (limit as f64 / self.w.min(self.h).max(1) as f64)
            .min(2560. / self.w.max(self.h).max(1) as f64)
            .min(1.);
        (
            (self.w as f64 * factor).round() as u32 & !1,
            (self.h as f64 * factor).round() as u32 & !1,
        )
    }
}

pub struct Capture {
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    staging: ID3D11Texture2D,
    ctx: ID3D11DeviceContext,
    screen: Display,
}
impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
impl Capture {
    pub fn new(screen: Display) -> Result<Self> {
        ensure!(
            displays().contains(&screen),
            "O monitor mudou. Selecione a tela de novo."
        );
        unsafe {
            let (mut dev, mut ctx) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            )?;
            let dev = dev.context("Direct3D indisponível")?;
            let dx: IDXGIDevice = dev.cast()?;
            let runtime: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dx)?.cast()?;
            let factory: IGraphicsCaptureItemInterop =
                windows::core::factory::<GraphicsCaptureItem, _>()?;
            let item: GraphicsCaptureItem =
                factory.CreateForMonitor(HMONITOR(screen.handle as _))?;
            let size = item.Size()?;
            ensure!(
                (size.Width as u32, size.Height as u32) == (screen.w, screen.h),
                "A resolução do monitor mudou"
            );
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                &runtime,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                size,
            )?;
            let session = pool.CreateCaptureSession(&item)?;
            session.SetIsCursorCaptureEnabled(true)?;
            let mut texture = None;
            dev.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: screen.w,
                    Height: screen.h,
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
            session.StartCapture()?;
            Ok(Self {
                screen,
                session,
                pool,
                ctx: ctx.unwrap(),
                staging: texture.unwrap(),
            })
        }
    }

    pub fn read(&self, width: u32, height: u32, buf: &mut Vec<u8>) -> Result<bool> {
        let Ok(mut frame) = self.pool.TryGetNextFrame() else {
            return Ok(false);
        };
        if let Ok(newer) = self.pool.TryGetNextFrame() {
            frame = newer;
        }
        let size = frame.ContentSize()?;
        let (w, h) = (self.screen.w, self.screen.h);
        ensure!(
            (size.Width as u32, size.Height as u32) == (w, h),
            "A tela mudou de tamanho. Reinicie a transmissão."
        );
        let surface: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
        let len = (width * height * 4) as usize;
        buf.resize(len, 0);
        unsafe {
            let tex: ID3D11Texture2D = surface.GetInterface()?;
            let mut desc = Default::default();
            tex.GetDesc(&mut desc);
            ensure!(
                desc.Width == w && desc.Height == h && desc.Format == DXGI_FORMAT_B8G8R8A8_UNORM
            );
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
        Ok(true)
    }
}

fn resize(src: &[u8], w: u32, h: u32, pitch: usize, out: &mut [u8], tw: u32, th: u32) {
    fn coord(i: u32, src: u32, dst: u32) -> (usize, usize, u32) {
        let n = ((2 * i + 1) as u64 * src as u64 * 128 / dst as u64).saturating_sub(128) as u32;
        (
            (n / 256) as usize,
            (n / 256 + 1).min(src - 1) as usize,
            n % 256,
        )
    }
    let cols: Vec<_> = (0..tw).map(|i| coord(i, w, tw)).collect();
    for (y, row) in out.chunks_exact_mut(tw as usize * 4).enumerate() {
        let (a, b, t) = coord(y as u32, h, th);
        let top = &src[a * pitch..];
        let bottom = &src[b * pitch..];
        for (px, &(l, r, u)) in row.chunks_exact_mut(4).zip(&cols) {
            for i in 0..3 {
                let blend = |v: &[u8]| v[l * 4 + i] as u32 * (256 - u) + v[r * 4 + i] as u32 * u;
                px[i] = ((blend(top) * (256 - t) + blend(bottom) * t) >> 16) as u8;
            }
            px[3] = 255;
        }
    }
}
