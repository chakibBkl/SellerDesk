import React from "react";
import ReactDOM from "react-dom/client";
import { BrowserRouter } from "react-router-dom";

import App from "./App";
import { LanguageProvider } from "./lib/i18n";
import { ManagementProvider } from "./lib/management";
import "./index.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <LanguageProvider>
      <ManagementProvider>
        <BrowserRouter>
          <App />
        </BrowserRouter>
      </ManagementProvider>
    </LanguageProvider>
  </React.StrictMode>,
);
