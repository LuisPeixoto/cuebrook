# 0003. The app measures itself inside the real webview

**Status:** accepted, phase 1.

## Situation

Tests in one browser do not say what WebView2, WKWebView and WebKitGTK do, and drivers for them are fragile or missing.

## Decision

With `CUEBROOK_SELF_CHECK=<file>`, the built app opens each view in frames of exact sizes, in both themes, both languages and the largest text. It looks for text
that is cut, things outside the window, pages that overflow and a font that did not load, writes a report and closes with an exit code. The pipeline
runs it on the three systems on every push.

## Cost

It finds broken layouts, not ugly ones. Pictures are still compared by eye, and flows get end-to-end tests from phase 2.
