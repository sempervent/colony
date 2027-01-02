use bevy::prelude::*;
use colony_core::ColonyPlugin;

mod ui_simple_text;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Compute Colony".into(),
                resolution: (1200.0_f32, 800.0_f32).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(ColonyPlugin)
        .add_plugins(ui_simple_text::SimpleTextUiPlugin)
        .run();
}
