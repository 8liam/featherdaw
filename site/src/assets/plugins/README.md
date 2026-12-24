# Plugin pictures

One picture of the editor of every built-in, named by its id without `openstudio.`. They are the app's own editors in the Dark theme, drawn without a window while a short song plays through them. Do not edit them by hand. Take them again after an editor changes, from the root of the repository:

```sh
cargo run -p studio-panels --example plugin_gallery -- site/src/assets/plugins --site
```

It needs `cwebp`, from the `webp` package of Homebrew or a Linux distribution. Words after the options, such as `prism tideline`, take only the pictures whose id holds one of them. The command fails when a built-in has no picture.

The preset, tab and sound of each picture are in `crates/panels/examples/plugin_gallery/config.rs`. A new built-in needs an entry there.
