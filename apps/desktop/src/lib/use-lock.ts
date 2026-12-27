import { useEffect } from "react";
import { go, parseRoute } from "./router.ts";
import type { Settings } from "./settings.ts";
import { useDesk } from "./use-library.tsx";

/** Closes the projects with a password after some time without anyone. What is in use stays open, and is tried again. */
export function useLock(after: Settings["lockAfter"]) {
  const { library } = useDesk();
  useEffect(() => {
    if (after === "never") return;
    let last = Date.now();
    const here = () => (last = Date.now());
    const signs = ["pointermove", "pointerdown", "keydown", "wheel"] as const;
    for (const sign of signs) addEventListener(sign, here, { passive: true });
    const timer = setInterval(async () => {
      if (Date.now() - last < Number(after) * 60_000) return;
      const before = await library.read().catch(() => null);
      if (!before?.vaults.some((one) => one.closed === null)) return;
      await library.closeProtected().catch(console.error);
      const route = parseRoute(location.hash.slice(1));
      // A page of something that closed would only say that it is not here.
      if (route.page === "media" || route.page === "project" || route.page === "task") go({ page: "projects" });
    }, 20_000);
    return () => {
      clearInterval(timer);
      for (const sign of signs) removeEventListener(sign, here);
    };
  }, [library, after]);
}
