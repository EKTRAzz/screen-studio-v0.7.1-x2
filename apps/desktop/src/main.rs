#![forbid(unsafe_code)]
use std::process::ExitCode;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod controls;
mod remux;
mod recovery;
use tracing::warn;
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with_writer(std::io::stderr)
        .init();

    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            #[cfg(windows)]
            if let Err(e) = desktop::run() {
                eprintln!("UI error: {e}");
                return ExitCode::FAILURE;
            }
            #[cfg(not(windows))]
            {
                eprintln!("The recording UI requires Windows 11 x64.");
                return ExitCode::FAILURE;
            }
        }
        [arg] if arg == "--diagnostics" => {
            println!("Screen Studio {}", env!("CARGO_PKG_VERSION"));
            println!("Target: {} / {}", std::env::consts::OS, std::env::consts::ARCH);
            println!("Windows bindings configured: {}", platform_windows::is_windows());
            println!("Supported target architecture: {}", platform_windows::is_supported_target());
            println!("Recording: WGC / DXGI / WASAPI / Windows H.264/HEVC-AAC");
            println!("Audio: optional process-tree capture, mic effects and WAV stems (Windows runtime unverified).");
            println!("Direct NVENC, AMF and Quick Sync: not implemented; Windows chooses its own encoder.");
            #[cfg(windows)] {
                use studio_core::hardware::Vendor;
                match platform_windows::adapters::enumerate() {
                    Ok(adapters) => for a in adapters {
                        println!("GPU: {} | PCI {:04x}:{:04x} | dedicated {} MiB | software={} | candidate={:?} (unverified)", a.name,a.vendor_id,a.device_id,a.dedicated_bytes / 1048576,a.software,if a.software { None } else { Vendor::from_pci(a.vendor_id).candidate() });
                    },
                    Err(e) => eprintln!("DXGI enumeration failed: {e}"),
                }
                println!("WGC support query: {:?}", platform_windows::adapters::wgc_supported());
            }
            if !platform_windows::is_supported_target() {
                warn!("Windows x64 is required for native capture development");
            }
        }
        [arg, source, destination] if arg == "--remux" => {
            if let Err(e) = remux::remux(std::path::Path::new(source), std::path::Path::new(destination)) {
                eprintln!("Remux failed (source retained): {e}"); return ExitCode::FAILURE;
            }
            println!("Remux saved: {} (source retained)", std::path::Path::new(destination).display());
        }
        [arg, dir] if arg == "--scan-partials" => {
            match recovery::scan(std::path::Path::new(dir)) {
                Ok(files) => { println!("{} candidate(s); stop all recording sessions before recovery.", files.len()); for (p, bytes) in files { println!("{bytes} bytes | {}", p.display()); } },
                Err(e) => { eprintln!("Scan failed: {e}"); return ExitCode::FAILURE; }
            }
        }
        [arg, path] if arg == "--verify-recording" => {
            if let Err(e) = recovery::verify(std::path::Path::new(path)) { eprintln!("Verification failed: {e}"); return ExitCode::FAILURE; }
            println!("Video and mapped audio decoded without reported errors: {}", std::path::Path::new(path).display());
        }
        [arg, source, destination] if arg == "--recover-partial" => {
            if let Err(e) = recovery::recover(std::path::Path::new(source), std::path::Path::new(destination)) { eprintln!("Recovery failed (source retained): {e}"); return ExitCode::FAILURE; }
            println!("Recovered readable partial to {}; original retained. Verify the new file before use.", std::path::Path::new(destination).display());
        }
        [arg] if arg == "--help" || arg == "-h" => {
            println!("screen-studio [--diagnostics | --help | --remux SOURCE DESTINATION | --scan-partials DIR | --verify-recording FILE | --recover-partial SOURCE DESTINATION]");
        }
        _ => {
            eprintln!("Unknown arguments; use --help");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
