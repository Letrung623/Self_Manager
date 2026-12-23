import type { ThemeArea } from './types';

/** The Lucide icons a theme may pick (ISC licence), kept in step with themeChoices.json by a test. */
const files = import.meta.glob<string>(
  '/node_modules/lucide-static/icons/{square-check-big,list-checks,layout-grid,clipboard-list,zap,rocket,flame,target,flag,trophy,crown,star,sparkles,heart,gem,timer,alarm-clock,hourglass,clock,coffee,calendar,calendar-days,table,compass,map,route,mountain,milestone,book,book-heart,notebook-pen,feather,pencil,lock,settings,sliders-horizontal,wrench,cpu,terminal,code,bug,shield,moon,sun,cloud,leaf,flower,cat,ghost,gamepad-2,music,ellipsis,menu}.svg',
  { query: '?raw', import: 'default', eager: true }
);

/** What goes inside `<svg viewBox="0 0 24 24">`. */
export const ICONS: Record<string, string> = Object.fromEntries(
  Object.entries(files).map(([path, svg]) => [
    path.split('/').pop()!.replace('.svg', ''),
    svg.slice(svg.indexOf('>', svg.indexOf('<svg')) + 1, svg.lastIndexOf('</svg>')).trim()
  ])
);

export const AREA_ICONS: Record<ThemeArea, string> = {
  'actually-output': 'square-check-big',
  pomodoro: 'timer',
  timetable: 'calendar-days',
  roadmap: 'compass',
  goals: 'target',
  diary: 'notebook-pen',
  settings: 'settings',
  more: 'ellipsis'
};
