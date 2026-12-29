# Translate QuarkFold Desktop

Choose the globe beside the theme button to switch languages immediately. English is the default. The development build remembers your choice in `language.txt` beside the theme preference.

| Menu | Source |
| --- | --- |
| English | English keys in the catalogs and application code |
| العربية | [Arabic](ar.json) |
| Español | [Spanish](es.json) |
| Français | [French](fr.json) |
| Deutsch | [German](de.json) |

The badge counts selectable desktop languages. Coverage is partial. The browser, archive editor, prompts for opening files in another app, progress estimates, queue controls, comparison tools and file tools include translations. Job history and the common engine errors are translated when they are shown. Rare internal and update errors, and messages from the system or from format libraries, stay in English and are always shown in full. Arabic mirrors the toolbar, navigation, file picker, dialog headers and action rows. Paths, filenames and measurements keep their original text. The CLI and Android preview have separate interfaces.

## Improve a translation

1. Edit the value on the right in the appropriate JSON file. Keep the English key on the left. Preserve format names, units, safety warnings and the La2o credit. Keep numbered fields such as `{0}` and `{1}` exactly once each. You can reorder them to fit the sentence.
2. Keep labels short. Check the affected dialog in both themes at 830 × 480. Include the language and a description of the change in your pull request. Follow the [contribution guide](../../../CONTRIBUTING.md).
3. For Arabic, edit [ar.json](ar.json) in ordinary reading order and regenerate [ar.display.json](ar.display.json) with the commands below. Commit both files. The generated strings adapt static labels to the desktop renderer. The generator never reads user files, passwords or archive names.

```sh
python -m pip install arabic-reshaper==3.0.0 python-bidi==0.6.7
python crates/app/locales/prepare_arabic.py
```

4. The app recognizes finished engine and app messages in [messages.rs](../src/messages.rs). When you reword one, update [its list](../src/messages/tables.rs) and the catalog keys. The tests report a message that no longer matches the source.

## Add a language

Copy an existing source catalog, translate its values and register its language code, native name and embedded JSON in [locale.rs](../src/locale.rs). Update this table and the language count in the main README. Use `tr` for static application text. For messages with variable values, use `locale::render` with a catalog template so only the template is translated and shaped. For example, `locale::render(ctx, "Item {0} of {1}", &["4", "10"])` keeps the numbers intact. Missing labels fall back to English. Verify the font covers the new writing system.

```sh
cargo test --locked -p quarkfold-desktop locale::tests
cargo run --locked -p quarkfold-desktop
```

The desktop binary embeds [Noto Naskh Arabic](https://github.com/google/fonts/tree/99c71a05dd6b9e1224bd42d3ecef52ad91f72f65/ofl/notonaskharabic) and its [SIL Open Font License](OFL.txt). The font license is also available by clicking the QuarkFold logo.
