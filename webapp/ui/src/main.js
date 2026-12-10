import { mount } from 'svelte';
// Fonts are bundled with the app rather than loaded from Google, so opening the page
// tells no third party who is using it.
import '@fontsource/inter/400.css';
import '@fontsource/inter/500.css';
import '@fontsource/inter/600.css';
import '@fontsource/space-grotesk/600.css';
import '@fontsource/space-grotesk/700.css';
import './app.css';
import App from './App.svelte';

mount(App, { target: document.getElementById('app') });

// On the hosted site, keep a copy of the app so it opens even without internet.
// (The Windows app has its files on the PC already.)
if ('serviceWorker' in navigator && location.protocol === 'https:') {
  navigator.serviceWorker.register('./sw.js').catch(() => {});
}
