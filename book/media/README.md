# Chapter illustrations (`book/media/`)

Place the chapter illustration JPEGs here using the filenames referenced from each
chapter, for example:

- `ch01-1792458868306-5258fd32.jpg`
- `ch08-1792459925283-d5aa2ae8.jpg`
- `ch21-1792464142478-39ab186c.jpg`

Markdown references look like `![Chapter N Illustration](../media/<filename>.jpg)`
and must not be deleted from the chapters when files are absent.

## Git LFS

Large JPEGs are tracked with Git LFS (see `/.gitattributes`). After installing Git
LFS once (`git lfs install`), `git add` of `book/media/*.jpg` stores the binary in
LFS.

## Builds without art

`scripts/build_book_pdf.py` skips missing illustrations cleanly (no broken-image
boxes) and prints a warning list. Pass `--strict` to fail the build when any
referenced `book/media/` image is missing.
