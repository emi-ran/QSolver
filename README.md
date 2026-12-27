# QSolver

[Türkçe](README-tr.md) | English

Select a question on your screen and get the answer from an AI model, in a thin bar right under it. For Windows 10 and 11.

![Answer bar](docs/images/bar.png)

[Download the latest version](https://github.com/emi-ran/QSolver/releases/latest)

## Features

- Press `Ctrl+Shift+Q`, drag over the question, read the answer. The shortcut can be changed.
- Works with multiple choice, fill in the blank, true/false, matching and open questions.
- Use Gemini or any OpenAI-compatible endpoint, such as OpenRouter or a local server.
- Add several providers and keys, turn them on or off, and use them in a fixed order or in rotation. When one fails or hits its limit, the next one takes over.
- Every solution is saved with its screenshot, steps and solve time, and can be searched.
- Answer-only mode, three thinking levels, start with Windows, light and dark theme, Turkish and English.

![Solutions](docs/images/solutions.png)

![Providers](docs/images/providers.png)

## Install

1. Download the `setup.exe` file from [Releases](https://github.com/emi-ran/QSolver/releases/latest) and run it. The installer is not signed, so Windows may show a warning.
2. Add a provider: for Gemini, a [Google AI Studio](https://aistudio.google.com/apikey) key is enough.
3. Press `Ctrl+Shift+Q` and select a question.

QSolver keeps running next to the clock. To close it completely, right-click its icon and choose Exit.

### Upgrading from version 1

1. Exit the old QSolver first, otherwise it holds the shortcut.
2. Install version 2. It offers to import your old keys and solutions on the first screen, and later under Settings.
3. When everything is there, you can delete the old `QSolver.exe`.

The import only copies. The old files stay in `%APPDATA%\QSolver`, where version 1 kept your keys as plain text; delete that folder once you no longer need it.

## Your data

| What | Where |
|---|---|
| Settings, providers, history and screenshots | `%APPDATA%\com.emiran.qsolver` |
| API keys | Windows Credential Manager |

The selected image goes only to the provider you use.

## Development

Built with Tauri 2, Rust and Svelte 5. You need Node.js, Rust and the Visual Studio C++ build tools.

```powershell
npm install
npm run tauri dev
npm run check
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

`src/` holds the interface, `src-tauri/` the Windows side, and [docs/contract.md](docs/contract.md) the commands and events between them. `npm run dev` opens the interface in a browser with sample data.

## License

MIT, see [LICENSE](LICENSE).

Special thanks to **Bayazıt S.**, whose idea started this project.
