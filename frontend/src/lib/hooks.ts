import { useEffect, useRef, useState } from "react";
import type { Result } from "./api";

export type ApiState<T> =
  | { loading: true; data?: undefined; error?: undefined; offline?: undefined }
  | { loading: false; data: T; error?: undefined; offline?: undefined }
  | { loading: false; data?: undefined; error: string; offline: boolean };

/**
 * Run one backend call and expose loading, data, error and a reload function.
 * The loader is kept in a ref so callers do not need to memoise it.
 */
export function useApi<T>(loader: () => Promise<Result<T>>, deps: unknown[]) {
  const loaderRef = useRef(loader);
  loaderRef.current = loader;
  const [state, setState] = useState<ApiState<T>>({ loading: true });
  const [nonce, setNonce] = useState(0);

  useEffect(() => {
    let live = true;
    setState({ loading: true });
    void loaderRef
      .current()
      .then((result) => {
        if (!live) return;
        if (result.ok) setState({ loading: false, data: result.data });
        else setState({ loading: false, error: result.error, offline: result.offline });
      })
      .catch((error: unknown) => {
        if (!live) return;
        setState({
          loading: false,
          error: error instanceof Error ? error.message : "Unexpected error",
          offline: false,
        });
      });
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, nonce]);

  return { ...state, reload: () => setNonce((n) => n + 1) };
}
