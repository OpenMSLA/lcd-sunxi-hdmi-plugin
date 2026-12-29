use drm::{
    Device,
    control::{
        Device as ControlDevice,
        connector::{self, Info},
        crtc,
        dumbbuffer,
        framebuffer,
        property,
    },
};

use anyhow::{Result, anyhow};
use drm_fourcc::DrmFourcc;
use std::{
    fs::{File, OpenOptions},
    os::fd::{AsFd, BorrowedFd},
    path::Path,
    thread,
    time::Duration,
};

pub struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl Device for Card {}
impl ControlDevice for Card {}

pub struct DPMS {
    pub handle: drm::control::property::Handle,
    pub on: Option<u64>,
    pub off: Option<u64>,
}

/// Wrapper around drm/kms calls
pub struct DrmWrapper {
    pub card: Card,
    pub dumb_fb: Option<dumbbuffer::DumbBuffer>,

    // Defines the public framebuffer handle field stored in the DRM wrapper struct.
    pub fb: Option<framebuffer::Handle>,
}

impl DrmWrapper {
    /// Opens drm device
    pub fn open_drm(path: &Path) -> Result<DrmWrapper> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;

        Ok(Self {
            card: Card(file),
            dumb_fb: None,
            fb: None,
        })
    }

    /// Returns info for the card's first connected connector, or None if no connector is connected.
    pub fn get_connector(&self) -> Result<Option<Info>> {
        Ok(self
            .card
            .resource_handles()?
            .connectors()
            .iter()
            .filter_map(|&h| self.card.get_connector(h, true).ok())
            .find(|c| c.state() == connector::State::Connected))
    }

    /// Retrieves the connector's current encoder and CRTC mode
    /// returning None if either is unavailable.
    pub fn get_current_crtc(&self, conn: &Info) -> Result<crtc::Info> {
        let Some(current_encoder) = conn
            .current_encoder()
            .and_then(|e| Some(self.card.get_encoder(e)))
        else {
            anyhow::bail!("Cannot get current encoder")
        };

        let Some(crtc_handle) = current_encoder?.crtc() else {
            anyhow::bail!("Cannot get current encoder crtc")
        };

        Ok(self.card.get_crtc(crtc_handle)?)
    }

    /// Initializes a dumb framebuffer and registers it with the DRM card using the given dimensions and pixel format.
    pub fn init_framebuffer(&mut self, width: u32, height: u32, format: DrmFourcc) -> Result<()> {
        self.dumb_fb = Some(self.card.create_dumb_buffer((width, height), format, 32)?);
        self.fb = Some(self.card.add_framebuffer(&self.dumb_fb.unwrap(), 24, 32)?);

        Ok(())
    }

    /// Maps the existing dumb framebuffer for CPU access, returning an error if it has not been created.
    pub fn get_map_framebuffer<'a>(&'a mut self) -> Result<dumbbuffer::DumbMapping<'a>> {
        Ok(match self.dumb_fb {
            Some(ref mut fb) => self.card.map_dumb_buffer(fb)?,
            None => return Err(anyhow::anyhow!("Dumb buffer not created")),
        })
    }

    /// Retrieves the connector's DPMS property and returns its handle
    /// along with the on and off enum values, or an error if not found.
    pub fn get_dpms(&self, conn: &Info) -> Result<DPMS> {
        let props = self.card.get_properties(conn.handle())?;

        let mut on = None;
        let mut off = None;
        for prop in props {
            let info = self.card.get_property(prop.0)?;
            if info.name().to_str() == Ok("DPMS") {
                if let property::ValueType::Enum(values) = info.value_type() {
                    for item in values.values().1 {
                        let Ok(val) = item.name().to_str() else {
                            continue;
                        };

                        match val.to_ascii_lowercase().as_str() {
                            "on" => on = Some(item.value()),
                            "off" => off = Some(item.value()),
                            _ => {},
                        }
                    }
                }

                return Ok(DPMS {
                    handle: prop.0,
                    on,
                    off,
                });
            }
        }

        Err(anyhow!("Cannot find DPMS prop"))
    }

    /// Reinitializes the display by toggling DPMS off and on for the given connector with a short delay between.
    pub fn reinit_display(&self, conn: &Info, dpms: DPMS) -> Result<()> {
        if let Some(off) = dpms.off {
            self.card
                .set_property(conn.handle(), dpms.handle, property::RawValue::from(off))?;
        }

        thread::sleep(Duration::from_millis(300));

        if let Some(on) = dpms.on {
            self.card
                .set_property(conn.handle(), dpms.handle, property::RawValue::from(on))?;
        }

        Ok(())
    }
}

impl Drop for DrmWrapper {
    fn drop(&mut self) {
        if let Some(fb) = self.fb {
            let _ = self.card.destroy_framebuffer(fb);
        }

        if let Some(dumb) = self.dumb_fb {
            let _ = self.card.destroy_dumb_buffer(dumb);
        }
    }
}
