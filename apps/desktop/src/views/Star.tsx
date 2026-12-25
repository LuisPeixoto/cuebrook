import { fill, Icon } from "@cuebrook/ui";
import { useText } from "../lib/i18n/index.tsx";
import type { ProjectSummary } from "../lib/library.ts";
import { useDesk } from "../lib/use-library.tsx";

export function Star({ project }: { project: ProjectSummary }) {
  const t = useText().projects;
  const { library, run } = useDesk();
  return (
    <button
      type="button"
      className="star"
      aria-pressed={project.favorite}
      aria-label={fill(t.favorite, { name: project.name })}
      onClick={(event) => {
        event.stopPropagation();
        void run(() => library.markFavorite(project.id, !project.favorite));
      }}
    >
      <Icon name="star" size={16} />
    </button>
  );
}
