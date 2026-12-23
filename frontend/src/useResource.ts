import { useEffect, useState } from "react";
export function useResource<T>(
  load: () => Promise<T>,
  dependencies: readonly unknown[],
) {
  const [attempt, setAttempt] = useState(0);
  const key = JSON.stringify([...dependencies, attempt]);
  const [state, setState] = useState<{
    key: string;
    data?: T;
    error?: unknown;
  }>({ key: "" });
  useEffect(() => {
    let active = true;
    load()
      .then((data) => {
        if (active) setState({ key, data });
      })
      .catch((error) => {
        if (active) setState({ key, error });
      });
    return () => {
      active = false;
    };
    // The serializable query identity is supplied by the caller, independent of its closure.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return {
    data: state.key === key ? state.data : undefined,
    error: state.key === key ? state.error : undefined,
    loading: state.key !== key,
    retry: () => setAttempt((value) => value + 1),
  };
}
