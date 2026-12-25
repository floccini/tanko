import { Component, type ErrorInfo, type ReactNode } from "react";

type Props = {
  /** O que aparece no lugar da parte que falhou. */
  fallback: (error: Error, reset: () => void) => ReactNode;
  children: ReactNode;
};

/**
 * Segura um erro ao desenhar a tela. Sem isto o React desmonta tudo e a janela
 * fica vazia, sem saída.
 */
export class ErrorBoundary extends Component<Props, { error: Error | null }> {
  override state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  override componentDidCatch(error: Error, info: ErrorInfo) {
    console.error(error, info.componentStack);
  }

  override render() {
    const { error } = this.state;
    return error ? this.props.fallback(error, () => this.setState({ error: null })) : this.props.children;
  }
}
