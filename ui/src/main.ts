import '@fontsource/be-vietnam-pro/400.css';
import '@fontsource/be-vietnam-pro/500.css';
import '@fontsource/be-vietnam-pro/600.css';
import '@fontsource/be-vietnam-pro/700.css';
import '@fontsource/be-vietnam-pro/800.css';
import './base.css';
import { mount } from 'svelte';
import Root from './Root.svelte';

mount(Root, {
  target: document.getElementById('app')!
});
