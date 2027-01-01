import { useEffect, useRef, useState } from "react";
import { api, type Summary } from "./api";
import { useResource } from "./useResource";

export const pageSize = 12;
const maxOffset = 10000;
const maxLength = (Math.floor(maxOffset / pageSize) + 1) * pageSize;
// Keep restore requests within the feed API's 100-row limit, including lookahead.
const restoreBatch = 96;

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

function appendPage(list: List, page: List): List {
  // A story that moved between requests keeps its first place.
  const known = new Set(list.stories.map(({ id }) => id));
  return {
    ...page,
    stories: [
      ...list.stories,
      ...page.stories.filter(({ id }) => !known.has(id)),
    ],
  };
}

async function restoreList(query: Query): Promise<List> {
  const pages = Math.ceil(Number(history.state?.stories) / pageSize) || 1;
  const length = Math.max(pageSize, Math.min(maxLength, pages * pageSize));
  const anchor = history.state?.position?.id;
  let list = await fetchPage(query, 0, Math.min(length, restoreBatch));
  while (list.more && list.next < length) {
    const page = await fetchPage(
      query,
      list.next,
      Math.min(length - list.next, restoreBatch),
    );
    list = appendPage(list, page);
  }
  // New entries can move the anchor beyond the previous length.
  if (anchor && list.more && !list.stories.some(({ id }) => id === anchor)) {
    const page = await fetchPage(
      query,
      list.next,
      Math.min(maxLength - list.next, restoreBatch),
    );
    list = appendPage(list, page);
  }
  return list;
}

export function useFeed(
  query: Query | undefined,
  identity: readonly unknown[],
) {
  const first = useResource<List>(
    () =>
      query
        ? restoreList(query)
        : Promise.resolve({ stories: [], next: 0, more: false }),
    identity,
  );
  const [grown, setGrown] = useState<{
    first: List;
    list: List;
    status: Status;
  }>();
  const pending = useRef<{ first: List; offset: number }>(undefined);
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
    if (!base || !query || !list?.more || pending.current?.first === base)
      return;
    const request = { first: base, offset: list.next };
    pending.current = request;
    change((value) => value, "loading");
    try {
      while (pending.current === request) {
        const offset = request.offset;
        const page = await fetchPage(query, offset, pageSize).catch(
          (error: unknown) => {
            if (offset === request.offset) throw error;
          },
        );
        if (pending.current !== request) return;
        // A removal shifted the next page while this response was in flight.
        if (!page || offset !== request.offset) continue;
        change((value) => appendPage(value, page), "idle");
        return;
      }
    } catch {
      if (pending.current === request) change((value) => value, "failed");
    } finally {
      if (pending.current === request) pending.current = undefined;
    }
  }

  function remove(id: string) {
    const request = pending.current;
    const loading = request && request.first === base;
    if (loading) request.offset--;
    change(
      (value) => ({
        ...value,
        stories: value.stories.filter((story) => story.id !== id),
        next: value.next - 1,
      }),
      loading ? "loading" : (current?.status ?? "idle"),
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
