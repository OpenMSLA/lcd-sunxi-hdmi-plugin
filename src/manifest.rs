use msla_plugin_system::types::manifest::{GeneralInfo, PluginManifest};

/// Manifest declaration
///
/// Change it for your plugin
pub const MANIFEST: PluginManifest = PluginManifest {
    general_info: GeneralInfo {
        version: 1,
        plugin_id: "ru.andcool.lcd_sunxi_hdmi_plugin",
    },
};
