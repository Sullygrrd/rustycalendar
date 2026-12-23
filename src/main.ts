import { createApp } from 'vue';
import App from './App.vue';
import './app.css';
import { startTheme } from './theme';

// Apparence (Système, Clair, Sombre) appliquée avant le premier rendu
startTheme();

// Créer et monter l'application Vue
const app = createApp(App);
app.mount('#app');
