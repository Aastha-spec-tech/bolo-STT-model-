import React from 'react';
import ReactDOM from 'react-dom/client';
import './styles.css';
import SettingsApp from './windows/settings/App';
import OverlayApp from './windows/overlay/App';

const params = new URLSearchParams(window.location.search);
const which = params.get('window') ?? 'settings';

const root = ReactDOM.createRoot(document.getElementById('root')!);
root.render(
  <React.StrictMode>
    {which === 'overlay' ? <OverlayApp /> : <SettingsApp />}
  </React.StrictMode>,
);
