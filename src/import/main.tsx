import React from 'react';
import ReactDOM from 'react-dom/client';
import '../index.css';
import '../i18n';
import { ImportWindow } from './ImportWindow';

ReactDOM.createRoot(document.getElementById('root')!).render(<React.StrictMode><ImportWindow /></React.StrictMode>);
