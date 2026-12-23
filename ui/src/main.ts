import '@fontsource/be-vietnam-pro/400.css';
import '@fontsource/be-vietnam-pro/500.css';
import '@fontsource/be-vietnam-pro/600.css';
import '@fontsource/be-vietnam-pro/700.css';
import '@fontsource/be-vietnam-pro/800.css';
import '@fontsource-variable/nunito';
import '@fontsource-variable/quicksand';
import '@fontsource-variable/baloo-2';
import '@fontsource-variable/lora';
import '@fontsource-variable/jetbrains-mono';
import './base.css';
import { mount } from 'svelte';
import Root from './Root.svelte';
import { recordUiError, scriptLocation, stackLocation } from './lib/api';

window.addEventListener('error', (e) => recordUiError(e.error, scriptLocation(e.filename, e.lineno, e.colno)));
window.addEventListener('unhandledrejection', (e) => recordUiError(e.reason, stackLocation(e.reason)));

mount(Root, {
  target: document.getElementById('app')!
});
