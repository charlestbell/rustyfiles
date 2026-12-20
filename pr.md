# The Save dialog can convert a picture to another format

<!-- claude-projects-attribution: {"github_login":"charlestbell"} -->

**What was wrong** (link the issue)

Closes #ISSUE. When an app saves a picture, the Save dialog offers only the app's own types. Chrome's "Save image as" on a WebP lists "WEBP File" and "All Files". The app writes the bytes it has, so a `.jpg` name still gives a WebP file. Converting meant a second trip through the right-click Convert menu.

**What this changes**

In a Save dialog whose chosen type is a picture the converter reads, the type list gets "Convert to JPEG", "Convert to PNG" and the converter's other targets, under the app's own types. **It reuses the existing converter. It doesn't add a new one.**
- The list is `rf_convert::picture_targets`, the same list the right-click Convert menu uses. Formats the app already offers are left out. A format added to the converter later shows up here with no change.
- The conversion is `convert_cli::menu_picture`, the right-click menu's Convert, with its default options.

Everything else about the dialog works as before. Choosing a "Convert to …" type filters the file list to that type, and the name's extension follows it. A typed name without an extension gets the chosen one, and the overwrite prompt asks about the file you'll actually get.

How it works when you press Save:
1. The app is handed the name you chose (`photo.jpg`), with one of its own types as the filter index. It writes its own format there, as it would today.
2. A windowless `rustyfiles --convert-saved` waits until the app has finished. That means the file is there, not empty, the same size twice in a row, and not open elsewhere. If you agreed to replace an existing file, it waits for the app's new version. It gives up after 30 minutes.
3. It converts the file and puts the result under the same name. The app's download list and "Show in folder" open the converted file. If the conversion fails, the file gets its own extension back (`photo.webp`), so it isn't left mislabeled.

It runs in a separate process because a rustyfiles started only for the dialog quits when the dialog closes, and the app writes after that.

Files:
- `rf-app/src/save_convert.rs` (new): the types and the job. Includes unit tests.
- `rf-app/src/picker.rs`: adds the types, keeps the filter index the app sees within its own types, and starts the job.
- `rf-app/src/lib.rs`: the `--convert-saved` argument.
- `rf-app/src/i18n_en.rs`: one string. "{} biçimine dönüştür" is my Turkish for "Convert to {}", so please check it.

4 files, +258 / −5. No new dependencies or settings.

**How I tried it**

Windows 11, debug build.
- `cargo test -p rf-app save_convert` and `cargo test -p rf-app picker` both pass (34 tests), and `rf-app` builds.
- I ran the job on a real WebP to each of the 9 targets (JPEG, PNG, AVIF, JPEG XL, TIFF, BMP, GIF, ICO, QOI), and on an AVIF to JPEG. Each result was a valid file of that format under the exact chosen name, with nothing left behind.
- Replacing an existing file works, including when the app finishes writing before the job starts. A picture that can't be converted is kept as `.webp`.
- In Chrome: right-click a WebP, choose Save image as, pick "Convert to JPEG", then Save. A few seconds later the `.jpg` is a real JPEG, and Chrome's download list opens it.

![The Save dialog from Chrome with the Convert to … types](https://raw.githubusercontent.com/charlestbell/rustyfiles/pr-assets/save-dialog-convert.png)

**What I did not try**

- Windows 10, and the ARM64 build.
- Apps other than Chrome.
- A PC that doesn't know an extension such as `.qoi` or `.jxl`. Chrome may add `.webp` back to the name there, and the file then stays a WebP.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

