mod manifest;

#[plugin_macro::plugin]
mod plugin {
    use crate::manifest::MANIFEST;
    use msla_plugin_system::types::plugin_api::{PluginInfo, PluginLifecycle};

    struct TemplatePlugin {}

    impl TemplatePlugin {
        /// Inside macro, rust calls Plugin::new() to create new plugin instance
        pub fn new() -> Self {
            Self {}
        }
    }

    #[plugin_feat(main)]
    impl PluginLifecycle for TemplatePlugin {
        fn on_load(&mut self) {
            println!("on_load()")
        }

        fn on_unload(&mut self) {
            println!("on_unload()")
        }

        fn get_info(&self) -> PluginInfo {
            PluginInfo {
                ver: MANIFEST.general_info.version,
                plugin_id: MANIFEST.general_info.plugin_id.to_string(),
                plugin_type: MANIFEST.general_info.plugin_type.clone(),
            }
        }
    }

    /*
    Test plugin feature
    Will be removed later

    #[plugin_feat(greet)]
    impl PluginGreet for TemplatePlugin {
        fn print_greet(&mut self, name: String) {
            println!(
                "Hello from {} plugin, {}!",
                MANIFEST.general_info.plugin_id,
                name.to_string()
            )
        }

        fn print_number(&self, n: u8) {
            println!("Your number is: {n}")
        }

        fn return_str(&self) -> String {
            String::from("Hello")
        }

        fn return_ok(&self) -> Result<String, PluginError> {
            Ok(String::from("It's ok!"))
        }

        fn return_err(&self) -> Result<(), PluginError> {
            Err(PluginError::new("It's an error :(", PluginErrorKind::Other))
        }

        fn return_some(&self) -> Option<String> {
            Some(String::from("Yay! Some!"))
        }

        fn return_none(&self) -> Option<String> {
            None
        }
    }
    */
}
