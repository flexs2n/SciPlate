import type { TextSpan } from './types';

export type SpanFormatAction = 'bold' | 'italic' | 'superscript' | 'subscript';

interface StyledChar {
  ch: string;
  bold: boolean;
  italic: boolean;
  script: 'normal' | 'superscript' | 'subscript';
  color: string | null;
  hyperlink: string | null;
}

function spansToChars(spans: TextSpan[]): StyledChar[] {
  const chars: StyledChar[] = [];
  for (const span of spans) {
    for (const ch of Array.from(span.text)) {
      chars.push({
        ch,
        bold: span.bold,
        italic: span.italic,
        script: span.script,
        color: span.color,
        hyperlink: span.hyperlink,
      });
    }
  }
  return chars;
}

function charsToSpans(chars: StyledChar[]): TextSpan[] {
  const spans: TextSpan[] = [];
  for (const c of chars) {
    const prev = spans[spans.length - 1];
    if (
      prev &&
      prev.bold === c.bold &&
      prev.italic === c.italic &&
      prev.script === c.script &&
      prev.color === c.color &&
      prev.hyperlink === c.hyperlink
    ) {
      prev.text += c.ch;
    } else {
      spans.push({
        text: c.ch,
        bold: c.bold,
        italic: c.italic,
        script: c.script,
        color: c.color,
        hyperlink: c.hyperlink,
      });
    }
  }
  return spans;
}

export function applyTextChangeToSpans(spans: TextSpan[], nextText: string): TextSpan[] {
  const prevChars = spansToChars(spans);
  const nextArr = Array.from(nextText);
  if (nextArr.length === 0) {
    return [];
  }
  if (prevChars.length === 0) {
    return [
      {
        text: nextText,
        bold: false,
        italic: false,
        script: 'normal',
        color: null,
        hyperlink: null,
      },
    ];
  }

  let prefix = 0;
  while (
    prefix < prevChars.length &&
    prefix < nextArr.length &&
    prevChars[prefix].ch === nextArr[prefix]
  ) {
    prefix += 1;
  }

  let suffix = 0;
  while (
    suffix < prevChars.length - prefix &&
    suffix < nextArr.length - prefix &&
    prevChars[prevChars.length - 1 - suffix].ch === nextArr[nextArr.length - 1 - suffix]
  ) {
    suffix += 1;
  }

  const template =
    prevChars[Math.max(0, Math.min(prefix - 1, prevChars.length - 1))] ?? prevChars[0];
  const inserted: StyledChar[] = nextArr.slice(prefix, nextArr.length - suffix).map((ch) => ({
    ch,
    bold: template.bold,
    italic: template.italic,
    script: template.script,
    color: template.color,
    hyperlink: template.hyperlink,
  }));

  const merged = [
    ...prevChars.slice(0, prefix),
    ...inserted,
    ...prevChars.slice(prevChars.length - suffix),
  ];
  return charsToSpans(merged);
}

export function toggleFormatOnRange(
  spans: TextSpan[],
  start: number,
  end: number,
  action: SpanFormatAction
): TextSpan[] {
  const chars = spansToChars(spans);
  if (chars.length === 0) {
    return spans;
  }
  const hasRange = end > start;
  const from = hasRange ? Math.max(0, Math.min(start, chars.length)) : 0;
  const to = hasRange ? Math.max(from, Math.min(end, chars.length)) : chars.length;
  const slice = chars.slice(from, to);
  if (slice.length === 0) {
    return spans;
  }

  if (action === 'bold') {
    const allBold = slice.every((c) => c.bold);
    for (let i = from; i < to; i++) {
      chars[i].bold = !allBold;
    }
  } else if (action === 'italic') {
    const allItalic = slice.every((c) => c.italic);
    for (let i = from; i < to; i++) {
      chars[i].italic = !allItalic;
    }
  } else if (action === 'superscript') {
    const allSup = slice.every((c) => c.script === 'superscript');
    for (let i = from; i < to; i++) {
      chars[i].script = allSup ? 'normal' : 'superscript';
    }
  } else if (action === 'subscript') {
    const allSub = slice.every((c) => c.script === 'subscript');
    for (let i = from; i < to; i++) {
      chars[i].script = allSub ? 'normal' : 'subscript';
    }
  }

  return charsToSpans(chars);
}
