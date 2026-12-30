//! A small 3D window with a slow frame now and then, to test the FPS readings: spin <seconds>

use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION, D3D11CreateDeviceAndSwapChain, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_MODE_DESC, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, WINDOW_EX_STYLE,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{Result, w};

fn main() -> Result<()> {
    let seconds = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    unsafe {
        let window: HWND = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Frame time test"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            100,
            100,
            500,
            300,
            None,
            None,
            None,
            None,
        )?;
        let description = DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                ..Default::default()
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 1,
            OutputWindow: window,
            Windowed: true.into(),
            ..Default::default()
        };
        let (mut chain, mut device, mut context) = (None, None, None);
        D3D11CreateDeviceAndSwapChain(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_FLAG(0),
            None,
            D3D11_SDK_VERSION,
            Some(&description),
            Some(&mut chain),
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
        let (chain, device, context) = (chain.unwrap(), device.unwrap(), context.unwrap());
        let buffer: ID3D11Texture2D = chain.GetBuffer(0)?;
        let mut target = None;
        device.CreateRenderTargetView(&buffer, None, Some(&mut target))?;

        let start = Instant::now();
        let mut frame = 0u32;
        while start.elapsed() < Duration::from_secs(seconds) {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
            let blue = (frame % 200) as f32 / 200.0;
            context.ClearRenderTargetView(target.as_ref().unwrap(), &[0.0, 0.0, blue, 1.0]);
            chain.Present(1, DXGI_PRESENT(0)).ok()?;
            frame += 1;
            if frame.is_multiple_of(150) {
                std::thread::sleep(Duration::from_millis(40));
            }
        }
        println!(
            "{frame} frames, {:.1} FPS",
            frame as f32 / start.elapsed().as_secs_f32()
        );
    }
    Ok(())
}
