mod manifest;

#[plugin_macro::plugin]
mod plugin {
    use std::{
        fs::{File, OpenOptions},
        path::PathBuf,
        process::Command,
        sync::Arc,
    };

    use crate::manifest::MANIFEST;
    use image::GenericImageView;
    use memmap2::MmapOptions;
    use msla_plugin_system::{
        PluginLCDAdapter,
        abi_types::error::{PluginError, PluginErrorKind},
        types::plugin_api::{PluginInfo, PluginLifecycle},
    };

    struct LCDSunxiHDMI {
        fb: Option<Arc<File>>,
    }

    impl LCDSunxiHDMI {
        pub fn new() -> Self {
            Self { fb: None }
        }

        /// Get DRM driver name
        fn get_device_name(&self) -> Result<String, PluginError> {
            let path = std::fs::read_link("/sys/class/drm/card0/device/driver")
                .map_err(|e| PluginError::new(format!("{e}"), PluginErrorKind::InvalidData))?;

            path.file_name()
                .and_then(|name| name.to_str())
                .map(String::from)
                .ok_or_else(|| {
                    PluginError::new(
                        "Cannot determine DRM driver name",
                        PluginErrorKind::InvalidData,
                    )
                })
        }

        /// Get id of connected display
        fn get_connected_display(&self) -> Result<String, PluginError> {
            let o = Command::new("sh")
                .arg("-c")
                .arg(format!(
                    "modetest -M {} -c 2>&1 | awk '$3 == \"connected\" {{print $1; exit}}'",
                    self.get_device_name()?
                ))
                .output()
                .map_err(|e| PluginError::new(format!("{e}"), PluginErrorKind::InvalidData))?;

            let id = String::from_utf8_lossy(&o.stdout).trim().to_string();

            if !o.status.success() || id.is_empty() {
                Err(PluginError::new(
                    format!(
                        "Cannot get HDMI display id: {}",
                        String::from_utf8_lossy(&o.stderr).trim()
                    ),
                    PluginErrorKind::Other,
                ))
            } else {
                Ok(id)
            }
        }

        /// Init display by reloading its state
        fn init_display(&self) -> Result<(), PluginError> {
            let dev = self.get_device_name()?;
            let id = self.get_connected_display()?;
            let o = Command::new("/usr/bin/modetest")
                .arg("-M")
                .arg(&dev)
                .arg("-w")
                .arg(format!("{id}:DPMS:3"))
                .output()
                .map_err(|e| PluginError::new(format!("{e}"), PluginErrorKind::InvalidData))?;

            if !o.status.success() {
                return Err(PluginError::new(
                    format!(
                        "cannot reinit display (3): {}",
                        String::from_utf8_lossy(&o.stderr).trim()
                    ),
                    PluginErrorKind::Other,
                ));
            }

            let o = Command::new("/usr/bin/modetest")
                .arg("-M")
                .arg(dev)
                .arg("-w")
                .arg(format!("{id}:DPMS:0"))
                .output()
                .map_err(|e| PluginError::new(format!("{e}"), PluginErrorKind::InvalidData))?;

            if !o.status.success() {
                return Err(PluginError::new(
                    format!(
                        "cannot reinit display (0): {}",
                        String::from_utf8_lossy(&o.stderr).trim()
                    ),
                    PluginErrorKind::Other,
                ));
            }

            Ok(())
        }
    }

    #[plugin_feat(main)]
    impl PluginLifecycle for LCDSunxiHDMI {
        fn on_load(&mut self) -> Result<(), PluginError> {
            self.init_display()?;
            self.fb = Some(Arc::new(
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open("/dev/fb0")
                    .map_err(|e| {
                        PluginError::new(
                            format!("Cannot open framebuffer: {e}"),
                            PluginErrorKind::InvalidInput,
                        )
                    })?,
            ));

            Ok(())
        }

        fn on_unload(&mut self) {
            if let Some(fb) = self.fb.take() {
                drop(fb);
            }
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
            let Some(fb) = self.fb.clone() else {
                return Err(PluginError::new(
                    "Framebuffer not init. Is the plugin started correctly?",
                    PluginErrorKind::NotConnected,
                ));
            };

            let img = image::open(image_path.clone()).map_err(|e| {
                PluginError::new(format!("Image open error: {e}"), PluginErrorKind::NotFound)
            })?;

            let (width, height) = img.dimensions();

            // Calculate the buffer size in bytes (4 bytes per pixel for 32-bit ARGB/XRGB)
            let fb_size = (width * height * 4) as usize;

            let mut mmap = unsafe {
                MmapOptions::new().len(fb_size).map_mut(&*fb).map_err(|e| {
                    PluginError::new(format!("Cannot map mem: {e}"), PluginErrorKind::InvalidData)
                })?
            };

            for (fb_index, (_x, _y, pixel)) in img.pixels().enumerate() {
                let channels = pixel.0;
                let luma = channels[0];

                let color_val = u32::from_be_bytes([255, luma, luma, luma]);

                let byte_offset = fb_index * 4;
                if byte_offset + 3 < mmap.len() {
                    mmap[byte_offset..byte_offset + 4].copy_from_slice(&color_val.to_ne_bytes());
                }
            }

            mmap.flush().map_err(|e| {
                PluginError::new(
                    format!("Cannot flush image to the fb: {e}"),
                    PluginErrorKind::BrokenPipe,
                )
            })?;

            Ok(())
        }

        fn clear_display(&mut self) -> Result<(), PluginError> {
            Ok(())
        }
    }
}
