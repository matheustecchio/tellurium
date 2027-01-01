const rows = () => document.querySelectorAll<HTMLElement>("[data-story-id]");

// Remember the first visible story, because its place can shift on return.
export function saveFeedPosition() {
  const row = [...rows()].find(
    (item) => item.getBoundingClientRect().bottom > 0,
  );
  if (!row || !window.scrollY) return;
  history.replaceState(
    {
      ...history.state,
      position: {
        y: window.scrollY,
        id: row.dataset.storyId,
        top: row.getBoundingClientRect().top,
      },
    },
    "",
  );
}

export function restoreFeedPosition() {
  const { position, ...state } = history.state ?? {};
  if (!position) return;
  history.replaceState(state, "");
  const row = [...rows()].find((item) => item.dataset.storyId === position.id);
  window.scrollTo(
    0,
    row
      ? window.scrollY + row.getBoundingClientRect().top - position.top
      : position.y,
  );
}
