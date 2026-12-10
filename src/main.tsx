import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import { setUiLocale } from "./i18n";
import { resolveInitialUiLocale } from "./i18n/locale";
import { settingsService } from "./services/settingsService";

async function start() {
  const preferredLanguage = resolveInitialUiLocale(navigator.languages);
  try {
    const settings = await settingsService.initializeApplicationLanguage(preferredLanguage);
    await setUiLocale(settings.language);
  } catch (error) {
    console.error('Failed to initialize the application language.', error);
  }

  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>
  );
}

void start();
