import { mount } from 'svelte';
import { boot } from '../lib/app.svelte';
import '../styles.css';
import AnswerApp from './AnswerApp.svelte';

await boot();
mount(AnswerApp, { target: document.body });
