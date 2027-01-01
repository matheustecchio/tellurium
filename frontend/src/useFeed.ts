import { useEffect, useRef, useState } from "react";
import { api, type Summary } from "./api";
import { useResource } from "./useResource";

export const pageSize = 12;
const maxOffset = 10000;
// One request restores up to this many stories. Scrolling loads the rest.
const maxRestored = 96;

type Query = NonNullable<Parameters<typeof api.feed>[0]>;
type List = { stories: Summary[]; next: number; more: boolean };
type Status = "idle" | "loading" | "failed";

// The extra row only shows whether another page exists.
async function fetchPage(
  query: Query,
  offset: number,
  size: number,
): Promise<List> {
  const { stories } = await api.feed({ ...query, limit: size + 1, offset });
  const next = offset + size;
  return {
    stories: stories.slice(0, size),
    next,
    more: stories.length > size && next <= maxOffset,
  };
}

// The history entry keeps the length, so Back returns to the same list.
function restoredSize() {
  const pages = Math.ceil(Number(history.state?.stories) / pageSize);
  return pages > 1 ? Math.min(maxRestored, pages * pageSize) : pageSize;
}

export function useFeed(
  query: Query | undefined,
  identity: readonly unknown[],
) {
  const first = useResource<List>(
    () =>
      query
        ? fetchPage(query, 0, restoredSize())
        : Promise.resolve({ stories: [], next: 0, more: false }),
    identity,
  );
  const [grown, setGrown] = useState<{
    first: List;
    list: List;
    status: Status;
  }>();
  const pending = useRef<List>(undefined);
  const base = first.data;
  const current = grown && grown.first === base ? grown : undefined;
  const list = current?.list ?? base;
  const count = list?.stories.length ?? 0;

  useEffect(() => {
    if (count > pageSize)
      history.replaceState({ ...history.state, stories: count }, "");
  }, [count]);

  function change(update: (list: List) => List, status: Status) {
    if (!base) return;
    setGrown((value) => ({
      first: base,
      list: update(value?.first === base ? value.list : base),
      status,
    }));
  }
  async function loadMore() {
    if (!base || !query || !list?.more || pending.current === base) return;
    pending.current = base;
    change((value) => value, "loading");
    try {
      const page = await fetchPage(query, list.next, pageSize);
      change((value) => {
        // A story that moved between requests keeps its first place.
        const known = new Set(value.stories.map(({ id }) => id));
        return {
          ...page,
          stories: [
            ...value.stories,
            ...page.stories.filter(({ id }) => !known.has(id)),
          ],
        };
      }, "idle");
    } catch {
      change((value) => value, "failed");
    } finally {
      pending.current = undefined;
    }
  }
  function remove(id: string) {
    change(
      (value) => ({
        ...value,
        stories: value.stories.filter((story) => story.id !== id),
        next: value.next - 1,
      }),
      current?.status ?? "idle",
    );
  }
  return {
    list,
    grew: !!base && count > base.stories.length,
    status: current?.status ?? "idle",
    loading: first.loading,
    error: first.error,
    retry: first.retry,
    loadMore,
    remove,
  };
}
