mod drm;
mod manifest;

#[plugin_macro::plugin]
mod plugin {
    use std::path::PathBuf;

    use crate::{drm::DrmWrapper, manifest::MANIFEST};
    use drm::control::{Device, connector};
    use image::GenericImageView;
    use msla_plugin_system::{
        PluginLCDAdapter,
        abi_types::error::{PluginError, PluginErrorKind},
        types::plugin_api::{PluginInfo, PluginLifecycle},
    };

    struct LCDSunxiHDMI {
        drm: Option<DrmWrapper>,
        connector: Option<connector::Info>,
    }

    impl LCDSunxiHDMI {
        pub fn new() -> Self {
            Self {
                drm: None,
                connector: None,
            }
        }
    }

    #[plugin_feat(main)]
    impl PluginLifecycle for LCDSunxiHDMI {
        fn on_load(&mut self) -> Result<(), PluginError> {
            let drm = DrmWrapper::open_drm(&PathBuf::from("/dev/dri/card0")).map_err(|e| {
                PluginError::new(
                    format!("Cannot open drm: {e}"),
                    PluginErrorKind::NotConnected,
                )
            })?;

            let Some(connector) = drm.get_connector().map_err(|e| {
                PluginError::new(
                    format!("Cannot get drm connector: {e}"),
                    PluginErrorKind::NotConnected,
                )
            })?
            else {
                return Err(PluginError::new(
                    "No active display found",
                    PluginErrorKind::NotConnected,
                ));
            };

            let dpms = drm.get_dpms(&connector).map_err(|e| {
                PluginError::new(
                    format!("Cannot get system DPMS: {e}"),
                    PluginErrorKind::Other,
                )
            })?;

            drm.reinit_display(&connector, dpms).map_err(|e| {
                PluginError::new(
                    format!("Cannot reinit display: {e}"),
                    PluginErrorKind::Other,
                )
            })?;

            self.drm = Some(drm);
            self.connector = Some(connector);

            Ok(())
        }

        fn on_unload(&mut self) {
            self.connector = None;
            self.drm = None;
        }

        fn get_info(&self) -> PluginInfo {
            PluginInfo {
                ver: MANIFEST.general_info.version,
                plugin_id: MANIFEST.general_info.plugin_id.to_string(),
            }
        }
    }

    #[plugin_feat(lcd_adapter)]
    impl PluginLCDAdapter for LCDSunxiHDMI {
        fn display_image(&mut self, image_path: PathBuf) -> Result<(), PluginError> {
            let drm = self.drm.as_mut().expect("plugin not init");
            let connector = self.connector.clone().expect("plugin not init");

            let img = image::open(image_path.clone()).map_err(|e| {
                PluginError::new(format!("Image open error: {e}"), PluginErrorKind::NotFound)
            })?;

            let (width, height) = img.dimensions();
            let crtc = drm.get_current_crtc(&connector).map_err(|e| {
                PluginError::new(
                    format!("Cannot get current CRTC: {e}"),
                    PluginErrorKind::Other,
                )
            })?;

            let Some(crtc_mode) = crtc.mode() else {
                return Err(PluginError::new(
                    "CRTC mode not available for this system",
                    PluginErrorKind::NotFound,
                ));
            };

            let display_size = crtc_mode.size();
            if display_size.0 != width as u16 || display_size.1 != height as u16 {
                return Err(PluginError::new(
                    format!(
                        "Unexpected image size: expected {}x{}, found: {width}x{height}",
                        display_size.0, display_size.1
                    ),
                    PluginErrorKind::InvalidInput,
                ));
            }

            drm.init_framebuffer(
                display_size.0 as u32,
                display_size.1 as u32,
                drm_fourcc::DrmFourcc::Argb8888,
            )
            .map_err(|e| {
                PluginError::new(
                    format!("Cannot create dumb DRM frame buffer {e}"),
                    PluginErrorKind::Other,
                )
            })?;

            {
                let mut mmap = drm.get_map_framebuffer().map_err(|e| {
                    PluginError::new(
                        format!("Cannot map dumb DRM frame buffer {e}"),
                        PluginErrorKind::Other,
                    )
                })?;

                for (fb_index, (_x, _y, pixel)) in img.pixels().enumerate() {
                    let channels = pixel.0;
                    let luma = channels[0];

                    let color_val = u32::from_be_bytes([255, luma, luma, luma]);

                    let byte_offset = fb_index * 4;
                    if byte_offset + 3 < mmap.len() {
                        mmap[byte_offset..byte_offset + 4]
                            .copy_from_slice(&color_val.to_ne_bytes());
                    }
                }
            }

            // Configures the CRTC to display the framebuffer on the connector using the selected mode
            drm.card
                .set_crtc(
                    crtc.handle(),
                    drm.fb,
                    (0, 0),
                    &[connector.handle()],
                    Some(crtc_mode),
                )
                .map_err(|e| {
                    PluginError::new(format!("Cannot set CRTC: {e}"), PluginErrorKind::Other)
                })?;

            Ok(())
        }

        fn clear_display(&mut self) -> Result<(), PluginError> {
            let Some(drm) = self.drm.as_mut() else {
                return Ok(());
            };
            if drm.dumb_fb.is_none() {
                return Ok(());
            }

            let mut mmap = drm.get_map_framebuffer().map_err(|e| {
                PluginError::new(
                    format!("Cannot map DRM framebuffer: {e}"),
                    PluginErrorKind::Other,
                )
            })?;

            mmap.fill(0);
            Ok(())
        }
    }
}
