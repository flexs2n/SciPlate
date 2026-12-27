interface GlyphProps {
  className?: string;
}

const BASE = 'h-4 w-4 shrink-0';

export function SciPlateLogo({ className = 'h-6 w-6 shrink-0' }: GlyphProps) {
  return (
    <svg viewBox="0 0 28 28" fill="none" className={className} aria-hidden="true">
      <rect width="28" height="28" rx="7" fill="#1A73E8" />
      <circle cx="14" cy="14" r="7.5" stroke="#FFFFFF" strokeWidth="2.2" />
      <circle cx="14" cy="14" r="3.1" fill="#5EEAD4" />
      <circle cx="20.2" cy="7.8" r="2.1" fill="#FDE68A" />
    </svg>
  );
}

export function IconLibraryGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <rect x="2.5" y="2.5" width="6" height="6" rx="1.5" />
      <rect x="11.5" y="2.5" width="6" height="6" rx="1.5" />
      <rect x="2.5" y="11.5" width="6" height="6" rx="1.5" />
      <circle cx="14.5" cy="14.5" r="3" />
    </svg>
  );
}

export function BrushGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M3 14.5C5.5 11.5 8 11.5 10 13.5C12 15.5 14.5 15.5 17 12.5" />
      <circle cx="5" cy="7.5" r="1.6" />
      <circle cx="10" cy="6" r="1.6" />
      <circle cx="15" cy="7.5" r="1.6" />
    </svg>
  );
}

export function TemplateGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <rect x="2.5" y="3" width="15" height="14" rx="2" />
      <path d="M2.5 7.5H17.5M8 7.5V17" />
    </svg>
  );
}

export function SymbolGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M4.5 15.5H8L6 11.5A4.8 4.8 0 1 1 14 11.5L12 15.5H15.5" />
    </svg>
  );
}

export function UploadGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M10 13V4M6.5 7.5L10 4L13.5 7.5" />
      <path d="M3.5 13.5V15.5A1.5 1.5 0 0 0 5 17H15A1.5 1.5 0 0 0 16.5 15.5V13.5" />
    </svg>
  );
}

export function CursorGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M4.5 3.5L15.5 10.2L10.4 11.3L8.2 16L4.5 3.5Z" />
    </svg>
  );
}

export function ArrowGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M4 15.5C6.5 9 11 11 15.5 4.5" />
      <path d="M11 4.5H15.5V9" />
    </svg>
  );
}

export function PenGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M11.5 4.5L15.5 8.5L7.5 16.5H3.5V12.5L11.5 4.5Z" />
      <path d="M9.5 6.5L13.5 10.5" />
    </svg>
  );
}

export function TextGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M4.5 5.5V4H15.5V5.5M10 4V16M7.5 16H12.5" />
    </svg>
  );
}

export function CurvedTextGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M3 13.5C6 8.5 14 8.5 17 13.5" />
      <path d="M7.5 6.5H12.5M10 6.5V10.5" />
    </svg>
  );
}

export function TableGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <rect x="2.5" y="3.5" width="15" height="13" rx="1.5" />
      <path d="M2.5 8H17.5M2.5 12.2H17.5M8 8V16.5M13 8V16.5" />
    </svg>
  );
}

export function AntibodyGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M10 10V17M10 10L4.5 4.5M10 10L15.5 4.5" />
      <path d="M6.8 3.5L9.5 6.2M13.2 3.5L10.5 6.2" />
    </svg>
  );
}

export function LoupeGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <circle cx="9.2" cy="9.2" r="5.5" strokeDasharray="2.5 2" />
      <path d="M13.5 13.5L17 17" />
    </svg>
  );
}

export function BracketGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M7.5 3.5C9.5 3.5 10 4.5 10 6V8C10 9.2 11 10 12.5 10C11 10 10 10.8 10 12V14C10 15.5 9.5 16.5 7.5 16.5" />
    </svg>
  );
}

export function ScissorsGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <circle cx="5.5" cy="6" r="2.2" />
      <circle cx="5.5" cy="14" r="2.2" />
      <path d="M7.5 7.2L16.5 14M7.5 12.8L16.5 6" />
    </svg>
  );
}

export function EraserGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M11.8 4.2L16.2 8.6L9.4 15.4H5.2L3.2 13.4L11.8 4.2Z" />
      <path d="M8.5 15.4H16.8" />
    </svg>
  );
}

export function GraphGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M3.5 3.5V16.5H16.5" />
      <path d="M6 14C8.5 13.5 9.5 7.5 12 7C14 6.5 15 5.5 16 5" />
      <circle cx="7.5" cy="12.5" r="1" fill="currentColor" />
      <circle cx="11.5" cy="7.5" r="1" fill="currentColor" />
      <circle cx="15" cy="5.5" r="1" fill="currentColor" />
    </svg>
  );
}

export function Cube3dGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M10 2.8L16.2 6.3V13.7L10 17.2L3.8 13.7V6.3L10 2.8Z" />
      <path d="M10 10L16.2 6.3M10 10L3.8 6.3M10 10V17.2" />
    </svg>
  );
}

export function GridGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <rect x="3" y="3" width="5.8" height="5.8" rx="1.2" />
      <rect x="11.2" y="3" width="5.8" height="5.8" rx="1.2" />
      <rect x="3" y="11.2" width="5.8" height="5.8" rx="1.2" />
      <rect x="11.2" y="11.2" width="5.8" height="5.8" rx="1.2" />
    </svg>
  );
}

export function UndoGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M6.5 6.5H12A4.5 4.5 0 1 1 12 15.5H8" />
      <path d="M8.5 4L5.5 6.5L8.5 9" />
    </svg>
  );
}

export function RedoGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M13.5 6.5H8A4.5 4.5 0 1 0 8 15.5H12" />
      <path d="M11.5 4L14.5 6.5L11.5 9" />
    </svg>
  );
}

export function ExportGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <path d="M10 3.5V12.5M6.8 6.7L10 3.5L13.2 6.7" />
      <path d="M4 12.5V15.2A1.3 1.3 0 0 0 5.3 16.5H14.7A1.3 1.3 0 0 0 16 15.2V12.5" />
    </svg>
  );
}

export function ImageGlyph({ className = BASE }: GlyphProps) {
  return (
    <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" className={className}>
      <rect x="2.8" y="3.8" width="14.4" height="12.4" rx="2" />
      <circle cx="7.2" cy="7.8" r="1.4" />
      <path d="M3.5 14L8 9.8L11.5 13L13.8 10.8L16.5 13.8" />
    </svg>
  );
}

export function BrushPreviewSvg({
  kind,
}: {
  kind: 'membrane' | 'dna' | 'rna' | 'vessel' | 'cells';
}) {
  if (kind === 'membrane') {
    return (
      <svg viewBox="0 0 80 28" className="h-7 w-16 shrink-0" aria-hidden="true">
        {[10, 22, 34, 46, 58, 70].map((x) => (
          <g key={x}>
            <line x1={x - 1.5} y1="9" x2={x - 1.5} y2="19" stroke="#94A3B8" strokeWidth="1.2" />
            <line x1={x + 1.5} y1="9" x2={x + 1.5} y2="19" stroke="#94A3B8" strokeWidth="1.2" />
            <circle cx={x} cy="7" r="3.6" fill="#2A9D8F" stroke="#1D3557" strokeWidth="1" />
            <circle cx={x} cy="21" r="3.6" fill="#457B9D" stroke="#1D3557" strokeWidth="1" />
          </g>
        ))}
      </svg>
    );
  }
  if (kind === 'dna') {
    return (
      <svg viewBox="0 0 80 28" className="h-7 w-16 shrink-0" aria-hidden="true">
        <path d="M6 8C18 8 22 20 34 20C46 20 50 8 62 8C68 8 72 11 76 14" fill="none" stroke="#1D3557" strokeWidth="2.2" />
        <path d="M6 20C18 20 22 8 34 8C46 8 50 20 62 20C68 20 72 17 76 14" fill="none" stroke="#2A9D8F" strokeWidth="2.2" />
        {[14, 28, 42, 56].map((x) => (
          <line key={x} x1={x} y1="10" x2={x} y2="18" stroke="#E76F51" strokeWidth="1.6" />
        ))}
      </svg>
    );
  }
  if (kind === 'rna') {
    return (
      <svg viewBox="0 0 80 28" className="h-7 w-16 shrink-0" aria-hidden="true">
        <path d="M8 14C20 6 32 22 44 14C56 6 66 20 74 14" fill="none" stroke="#475569" strokeWidth="1.5" />
        {[
          [12, 12, '#2A9D8F'],
          [26, 13, '#E76F51'],
          [40, 15, '#457B9D'],
          [54, 11, '#E9C46A'],
          [68, 15, '#2A9D8F'],
        ].map(([cx, cy, fill], i) => (
          <circle key={i} cx={Number(cx)} cy={Number(cy)} r="4" fill={String(fill)} stroke="#1D3557" strokeWidth="1" />
        ))}
      </svg>
    );
  }
  if (kind === 'vessel') {
    return (
      <svg viewBox="0 0 80 28" className="h-7 w-16 shrink-0" aria-hidden="true">
        <rect x="4" y="6" width="72" height="16" rx="8" fill="#FDE2E4" stroke="#C1121F" strokeWidth="2" />
        <ellipse cx="22" cy="14" rx="5.5" ry="3.2" fill="#B2182B" />
        <ellipse cx="42" cy="14" rx="5.5" ry="3.2" fill="#B2182B" />
        <ellipse cx="60" cy="14" rx="5.5" ry="3.2" fill="#B2182B" />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 80 28" className="h-7 w-16 shrink-0" aria-hidden="true">
      {[8, 25, 42, 59].map((x) => (
        <g key={x}>
          <rect x={x} y="5" width="14" height="18" rx="3" fill="#BAE6FD" stroke="#1D3557" strokeWidth="1.1" />
          <ellipse cx={x + 7} cy="13" rx="3.4" ry="2.6" fill="#2A9D8F" />
        </g>
      ))}
    </svg>
  );
}
