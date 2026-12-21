import { createApp } from 'vue';
import { installTauriApi } from './api';
import App from './App.vue';
import './styles.css';

installTauriApi();
createApp(App).mount('#app');
