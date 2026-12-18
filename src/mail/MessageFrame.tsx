import { useCallback, useState } from "react";
import type { SyntheticEvent } from "react";
import { strings } from "../i18n/strings";
import { lockBrowser } from "../shell/lockBrowser";
import { foldQuoted } from "./foldQuoted";

interface MessageFrameProps {
  /** HTML already sanitized in Rust. */
  html: string;
  allowRemoteImages: boolean;
  /** Off for spam, where everything stays in view. */
  foldHistory: boolean;
  title: string;
  onLink: (url: string) => void;
}

/**
 * Document for the isolated frame. Its own CSP is the second layer behind the
 * sanitizer: no scripts, no fonts, no frames, no network except images the
 * user asked for.
 */
export function frameDocument(html: string, allowRemoteImages: boolean): string {
  const images = allowRemoteImages ? "data: https:" : "data:";
  return (
    '<!doctype html><html><head><meta charset="utf-8">' +
    `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src ${images}">` +
    '<meta name="referrer" content="no-referrer">' +
    "<style>html,body{margin:0;padding:0}body{padding:12px;background:#fff;color:#191b23;" +
    // Not `anywhere`: it lets table columns shrink to one letter wide.
    "font:14px/1.5 'Segoe UI',sans-serif;overflow-wrap:break-word}img[src]{max-width:100%;height:auto}" +
    "table{max-width:100%}" +
    ".rl-image{display:inline-block;padding:0 4px;border-radius:4px;background:#f1f3f8;" +
    "color:#5c6070;font:12px/1.5 'Segoe UI',sans-serif}" +
    // Spam links, written out by the sanitizer. Inherited sender styles must
    // not be able to shrink or hide the real address.
    ".rl-link{text-decoration:underline dashed}" +
    ".rl-link-address{display:inline;padding:0 4px;border:1px solid #c3c6d7;border-radius:4px;" +
    "background:#fff;color:#434655;font:12px/1.5 Consolas,monospace;letter-spacing:normal;" +
    "text-transform:none;white-space:normal;word-break:break-all}" +
    ".rl-quote>summary{display:inline-block;margin:8px 0;padding:0 6px;list-style:none;cursor:pointer;" +
    "font:11px/12px 'Segoe UI',sans-serif;" +
    "border:1px solid #c3c6d7;border-radius:4px;background:#f1f3f8;color:#434655}" +
    ".rl-quote>summary::-webkit-details-marker{display:none}" +
    "</style></head><body>" +
    html +
    "</body></html>"
  );
}

/**
 * Replaces images that have no source (blocked, or not allowed) so the frame
 * shows no broken-image icons. The description becomes a small text label;
 * images without one keep their space, empty.
 */
export function tidyBlockedImages(doc: Document): void {
  doc.querySelectorAll("img:not([src])").forEach((node) => {
    const img = node as HTMLImageElement;
    const alt = img.getAttribute("alt")?.trim();
    if (!alt) {
      img.style.visibility = "hidden";
      return;
    }
    const label = doc.createElement("span");
    label.className = "rl-image";
    // Text only: the description comes from the sender.
    label.textContent = alt;
    img.replaceWith(label);
  });
}

/**
 * Renders a message without any privilege: `sandbox` omits `allow-scripts`,
 * so nothing inside can run or reach Tauri. `allow-same-origin` only lets the
 * app measure the height and intercept link clicks from outside.
 */
export function MessageFrame({
  html,
  allowRemoteImages,
  foldHistory,
  title,
  onLink,
}: MessageFrameProps) {
  const [height, setHeight] = useState(120);

  const onLoad = useCallback(
    (event: SyntheticEvent<HTMLIFrameElement>) => {
      const doc = event.currentTarget.contentDocument;
      if (!doc?.body) return;
      // The frame is its own document, with its own menu and keys.
      if (import.meta.env.PROD) lockBrowser(doc);
      tidyBlockedImages(doc);
      const history = foldHistory ? foldQuoted(doc, strings.compose.showQuoted) : null;
      // The root is never shorter than the frame, so folding back reads the body.
      history?.addEventListener("toggle", () => {
        const content = history.open ? doc.documentElement : doc.body;
        setHeight(Math.ceil(content.scrollHeight));
      });
      const measure = () => setHeight(Math.ceil(doc.documentElement.scrollHeight));
      measure();
      doc.querySelectorAll("img").forEach((img) => img.addEventListener("load", measure));
      const intercept = (e: Event) => {
        // Elements belong to the frame's realm, so avoid instanceof checks.
        const link = (e.target as Element | null)?.closest?.("a[href]");
        if (!link) return;
        e.preventDefault();
        const href = link.getAttribute("href");
        if (href) onLink(href);
      };
      doc.addEventListener("click", intercept);
      doc.addEventListener("auxclick", intercept);
    },
    [onLink, foldHistory],
  );

  return (
    <iframe
      className="rl-message__frame"
      title={title}
      sandbox="allow-same-origin"
      referrerPolicy="no-referrer"
      srcDoc={frameDocument(html, allowRemoteImages)}
      style={{ height }}
      onLoad={onLoad}
    />
  );
}
