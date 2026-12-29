/**
 * The colours and themes a note can have. The ids and the widget's four colours are repeated in
 * crates/core/src/notes/looks.rs; noteLooks.test.ts keeps the two alike.
 *
 * A look replaces the app's colour tokens inside the note, so everything in the note follows it and
 * reads the same under every theme of the app.
 */
export type NoteLook = {
  id: string;
  name: string;
  group: 'color' | 'theme';
  /** The note itself. */
  paper: string;
  /** Code, chips and hovered buttons. */
  shade: string;
  /** The title bar of the floating window and the selected card. */
  strong: string;
  ink: string;
  muted: string;
  /** Border of the note and of tick boxes. */
  line: string;
  /** Ticked boxes, list dots, focus. */
  accent: string;
  link: string;
  danger: string;
  /** Drawn behind the text. `marks` are its colours, which every text must stay readable on. */
  picture?: { background: string; marks: string[] };
};

const INK = '#1C2B2D';
const DANGER = '#A61B12';

const light = (look: Omit<NoteLook, 'ink' | 'danger' | 'accent'>): NoteLook => ({
  ink: INK,
  danger: DANGER,
  accent: look.link,
  ...look
});

const svg = (width: number, height: number, body: string) =>
  `url("data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns='http://www.w3.org/2000/svg' width='${width}' height='${height}' viewBox='0 0 ${width} ${height}'>${body}</svg>`
  )}")`;

const flower = (x: number, y: number, size: number, petal: string, heart: string) =>
  `<g transform='translate(${x} ${y}) scale(${size})'>` +
  [0, 72, 144, 216, 288].map((a) => `<ellipse cy='-7' rx='5' ry='7' fill='${petal}' transform='rotate(${a})'/>`).join('') +
  `<circle r='3' fill='${heart}'/></g>`;

const stars = [
  [16, 20, 6], [46, 52, 3], [82, 14, 4], [112, 44, 8], [150, 22, 3], [138, 78, 5], [24, 92, 4], [70, 104, 7], [104, 122, 3], [156, 134, 6], [40, 142, 3]
]
  .map(([x, y, r]) => `<path d='M${x} ${y - r}q0 ${r} ${r} ${r}q${-r} 0 ${-r} ${r}q0 ${-r} ${-r} ${-r}q${r} 0 ${r} ${-r}z' fill='#414C82'/>`)
  .join('');

export const NOTE_LOOKS: readonly NoteLook[] = [
  light({ id: 'yellow', name: 'Vàng', group: 'color', paper: '#FFF7D1', shade: '#FBEBA8', strong: '#FFE481', muted: '#5F5836', line: '#A88000', link: '#725400' }),
  light({ id: 'orange', name: 'Cam', group: 'color', paper: '#FFEFDF', shade: '#FDDFC2', strong: '#FFD0A3', muted: '#66533F', line: '#C76A12', link: '#8A4300' }),
  light({ id: 'pink', name: 'Hồng', group: 'color', paper: '#FFECF3', shade: '#FCD9E6', strong: '#FCC3D8', muted: '#674D58', line: '#D0487F', link: '#9C1F55' }),
  light({ id: 'purple', name: 'Tím', group: 'color', paper: '#F4EEFF', shade: '#E6DBFC', strong: '#D8C6FA', muted: '#584F6C', line: '#8A5FD6', link: '#6233B5' }),
  light({ id: 'blue', name: 'Xanh dương', group: 'color', paper: '#E9F3FF', shade: '#D3E6FC', strong: '#BBD8FB', muted: '#485769', line: '#3D7FD6', link: '#1A56A6' }),
  light({ id: 'teal', name: 'Xanh ngọc', group: 'color', paper: '#E2F8F4', shade: '#C8EFE8', strong: '#A9E5DB', muted: '#435B58', line: '#0B8C7E', link: '#07635A' }),
  light({ id: 'green', name: 'Xanh lá', group: 'color', paper: '#EBF8E4', shade: '#D6EFCA', strong: '#C0E5AE', muted: '#4B5A43', line: '#4A9130', link: '#2F661B' }),
  light({
    id: 'sticky', name: 'Giấy nhớ', group: 'theme', paper: '#FFEE9E', shade: '#F9E07A', strong: '#FFDD57', muted: '#5A5023', line: '#876300', link: '#6B4C00',
    picture: {
      background: `linear-gradient(315deg, transparent 15px, #F0D365 15px 16px, #F9DF78 16px 31px, transparent 31px) right bottom / 44px 44px no-repeat`,
      marks: ['#F0D365', '#F9DF78']
    }
  }),
  light({
    id: 'grid', name: 'Giấy kẻ ô', group: 'theme', paper: '#FDFDFB', shade: '#EBF1F5', strong: '#D5E4EE', muted: '#51606B', line: '#6487A0', link: '#1F5C85',
    picture: {
      background: 'linear-gradient(#DCE9F2 1px, transparent 1px) 0 0 / 20px 20px, linear-gradient(90deg, #DCE9F2 1px, transparent 1px) 0 0 / 20px 20px',
      marks: ['#DCE9F2']
    }
  }),
  {
    id: 'night', name: 'Đêm sao', group: 'theme', paper: '#1B2140', shade: '#2A3159', strong: '#333C6D', ink: '#F1F2FC', muted: '#BFC5E6', line: '#9FABE4', accent: '#FFD978', link: '#A9C8FF', danger: '#FFB3AA',
    picture: { background: `${svg(170, 156, stars)} 0 0 / 170px 156px`, marks: ['#414C82'] }
  },
  light({
    id: 'blossom', name: 'Hoa đào', group: 'theme', paper: '#FFF3F6', shade: '#FCE0E8', strong: '#FACBDA', muted: '#674D57', line: '#B03A63', link: '#98234F',
    picture: {
      background: [
        `${svg(120, 96, flower(94, 26, 1.7, '#FBD3DF', '#F5BACB') + flower(52, 16, 0.9, '#FDDFE8', '#F5BACB') + flower(104, 74, 0.8, '#FDDFE8', '#F5BACB'))} right top / 120px 96px no-repeat`,
        `${svg(110, 80, flower(24, 56, 1.4, '#FBD3DF', '#F5BACB') + flower(68, 66, 0.8, '#FDDFE8', '#F5BACB'))} left bottom / 110px 80px no-repeat`
      ].join(', '),
      marks: ['#FBD3DF', '#FDDFE8', '#F5BACB']
    }
  }),
  light({
    id: 'sea', name: 'Sóng biển', group: 'theme', paper: '#EAF8FD', shade: '#D0EDF7', strong: '#B2E1F1', muted: '#44586A', line: '#2C84A6', link: '#0B5876',
    picture: {
      background: `${svg(120, 44, "<path d='M0 14q30-14 60 0t60 0v30H0z' fill='#D2EFF8'/><path d='M0 28q30 12 60 0t60 0v16H0z' fill='#BCE5F2'/>")} left bottom / 120px 44px repeat-x`,
      marks: ['#D2EFF8', '#BCE5F2']
    }
  })
];

/** Null for no colour, and for one that only a newer version of the app knows. */
export function noteLook(id: string | null | undefined): NoteLook | null {
  return NOTE_LOOKS.find((l) => l.id === id) ?? null;
}

/** For the `style` of the element that is the note. Empty leaves the app's own colours. */
export function noteStyle(id: string | null | undefined): string {
  const l = noteLook(id);
  if (!l) return '';
  const tokens = {
    '--be-mat': l.paper,
    '--be-mat-2': l.shade,
    '--chinh-nhat': l.strong,
    '--chu': l.ink,
    '--chu-phu': l.muted,
    '--chu-nhat': l.muted,
    '--vien': l.line,
    '--vien-dam': l.line,
    '--chinh': l.accent,
    '--chinh-dam': l.link,
    '--tren-chinh': l.paper,
    '--nguy-hiem': l.danger,
    color: l.ink,
    background: [l.picture?.background, l.paper].filter(Boolean).join(', ')
  };
  return Object.entries(tokens).map(([k, v]) => `${k}: ${v}`).join('; ');
}
