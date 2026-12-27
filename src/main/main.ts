import { mount } from 'svelte';
import { boot } from '../lib/app.svelte';
import '../styles.css';
import App from './App.svelte';

await boot();
mount(App, { target: document.body });
