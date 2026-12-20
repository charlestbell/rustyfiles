# Enhancement: The Save dialog can convert a picture to another format

### What's missing?

When a browser saves a picture through rustyfiles' Save dialog, the file type list only offers the picture's own format. In Chrome, "Save image as" on a WebP shows just **WEBP File** and **All Files**. Typing `photo.jpg` doesn't help: Chrome still writes WebP bytes, so you get a WebP named `.jpg`.

Getting a JPEG or PNG means saving the WebP, finding it, right-clicking it, choosing Convert, and deleting the original.

### Why it's worth it

Downloading pictures from the web is one of the most common reasons people convert images. WebP and AVIF are now what most sites serve, and many apps still want JPEG or PNG. This is especially useful for video editors and creative people.

### Suggested behaviour

In a Save dialog whose file type is a picture the converter reads, list the converter's targets under the app's own types:

- WEBP File
- All Files
- Convert to JPEG
- Convert to PNG
- Convert to AVIF, JPEG XL, TIFF, BMP, GIF, ICO, QOI

Choosing one saves the picture in that format. Everything else behaves as it does today. For example, the file list filters to the chosen type, and the name's extension follows it.

It uses existing converters, so no new conversion code is needed.

I already built it, A PR is in PR_LINK.

![The Save dialog's file type list with the Convert to … entries](https://raw.githubusercontent.com/charlestbell/rustyfiles/pr-assets/save-dialog-convert.png)

### rustyfiles version

1.3.1

### Windows version

Windows 11
