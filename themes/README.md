# Bundled themes

Each JSON file uses the GPUI Component theme configuration format. Edit its
`colors` to change the palette in the next build. To add a theme, add a JSON
file here and register it in [src/app/theme.rs](../src/app/theme.rs) with a
unique, stable ID. DuxViewer stores that ID in the user's configuration
directory and embeds the palettes into the executable with `include_str!`.

Palette sources for [Catppuccin Mocha](https://catppuccin.com/palette/) and
[Tokyo Night](https://github.com/folke/tokyonight.nvim/blob/main/extras/windows_terminal/tokyonight_night.json).
