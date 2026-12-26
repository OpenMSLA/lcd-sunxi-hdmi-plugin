use msla_plugin_system::types::{
    manifest::{GeneralInfo, PluginManifest},
    plugin_api::PluginType,
};

/// Manifest declaration
///
/// Change it for your plugin
pub const MANIFEST: PluginManifest = PluginManifest {
    general_info: GeneralInfo {
        version: 0,
        plugin_id: "net.openmsla.template_plugin",
        plugin_type: PluginType::LCDAdapter,
    },
};
