use studio_core::{hardware::*, media::EncoderKind::*};
#[test] fn vendor_is_only_a_candidate() { assert_eq!(Vendor::from_pci(0x10de).candidate(), Some(Nvenc)); assert!(choose_encoder(Nvenc, &[MediaFoundation]).is_err()); }
#[test] fn auto_prefers_verified_vendor() { assert_eq!(choose_encoder(Auto, &[MediaFoundation, Amf, Nvenc]).unwrap(), Amf); }
#[test] fn auto_uses_verified_fallback() { assert_eq!(choose_encoder(Auto, &[MediaFoundation]).unwrap(), MediaFoundation); assert!(choose_encoder(Auto, &[]).is_err()); }
#[test] fn capture_auto_and_manual() { assert_eq!(CapturePreference::Auto.resolve(false).unwrap(), CapturePreference::Dxgi); assert_eq!(CapturePreference::Auto.resolve(true).unwrap(), CapturePreference::Wgc); assert!(CapturePreference::Wgc.resolve(false).is_err()); assert_eq!(CapturePreference::Dxgi.resolve(true).unwrap(), CapturePreference::Dxgi); assert!(CapturePreference::from_index(3).is_err()); }
#[test] fn padding_and_orientation() { let mut out = vec![99]; pack_bottom_up_bgra(&[1,2,3,4,9,9,5,6,7,8],1,2,6,&mut out).unwrap(); assert_eq!(out,vec![5,6,7,8,1,2,3,4]); }
#[test] fn invalid_pixel_geometry() { let mut out = vec![]; assert!(pack_bottom_up_bgra(&[0;4],1,2,4,&mut out).is_err()); assert!(pack_bottom_up_bgra(&[],0,1,0,&mut out).is_err()); assert!(pack_bottom_up_bgra(&[0;8],2,1,4,&mut out).is_err()); }
