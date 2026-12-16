# Translate QuarkFold Desktop

Choose the globe beside the theme button to switch languages immediately. English is the default. The development build remembers your choice in `language.txt` beside the theme preference.

| Menu | Source |
| --- | --- |
| English | English keys in the catalogs and application code |
| العربية | [Arabic](ar.json) |
| Español | [Spanish](es.json) |
| Français | [French](fr.json) |
| Deutsch | [German](de.json) |

The badge counts selectable desktop languages. Coverage is partial. The browser, main archive actions and common dialog controls are translated. Some explanations, queue messages, errors and benchmark details still use English. The layout remains left to right. The CLI and Android preview have separate interfaces.

## Improve a translation

1. Edit the value on the right in the appropriate JSON file. Keep the English key on the left. Preserve format names, units, safety warnings and the La2o credit.
2. Keep labels short. Check the affected dialog in both themes at 830 × 480. Include the language and a description of the change in your pull request. Follow the [contribution guide](../../../CONTRIBUTING.md).
3. For Arabic, edit [ar.json](ar.json) in ordinary reading order and regenerate [ar.display.json](ar.display.json) with the commands below. Commit both files. The generated strings adapt static labels to the desktop renderer. The generator never reads user files, passwords or archive names.

```sh
python -m pip install arabic-reshaper==3.0.0 python-bidi==0.6.7
python crates/app/locales/prepare_arabic.py
```

## Add a language

Copy an existing source catalog, translate its values and register its language code, native name and embedded JSON in [locale.rs](../src/locale.rs). Update this table and the language count in the main README. Use `tr` for application text only. Missing labels fall back to English. Verify the font covers the new writing system.

```sh
cargo test --locked -p quarkfold-desktop locale::tests
cargo run --locked -p quarkfold-desktop
```

The desktop binary embeds [Noto Naskh Arabic](https://github.com/google/fonts/tree/99c71a05dd6b9e1224bd42d3ecef52ad91f72f65/ofl/notonaskharabic) and its [SIL Open Font License](OFL.txt). The font license is also available by clicking the QuarkFold logo.
