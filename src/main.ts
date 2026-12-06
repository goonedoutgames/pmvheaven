import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';

// Block the webview's default context menu & reload shortcuts in release builds.
if (!import.meta.env.DEV) {
  window.addEventListener('contextmenu', (e) => {
    const t = e.target as HTMLElement;
    if (!t.closest('input, textarea')) e.preventDefault();
  });
  window.addEventListener('keydown', (e) => {
    if (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r')) e.preventDefault();
  });
}

export default mount(App, { target: document.getElementById('app')! });
