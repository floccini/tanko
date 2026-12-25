import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { ErrorBoundary } from "./ErrorBoundary";
import { WindowFailure } from "./Failure";
import "./styles.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ErrorBoundary fallback={(error) => <WindowFailure error={error} />}>
      <App />
    </ErrorBoundary>
  </StrictMode>,
);
