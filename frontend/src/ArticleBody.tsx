import type { Schema, Story } from "./api";
import { useReader } from "./ReaderContext";
import { Citation } from "./StoryReporting";

export function ArticleBody({
  story,
  article,
}: {
  story: Story;
  article: Schema<"Article">;
}) {
  const { t } = useReader();
  const cite = (id: string) => (
    <Citation
      key={id}
      id={id}
      label={story.sources.find((source) => source.id === id)?.publisher}
    />
  );
  return (
    <div className="article-body">
      <section className="key-points">
        <h2>{t("keyPoints")}</h2>
        <ul>
          {article.points.map((point) => (
            <li key={point}>{point}</li>
          ))}
        </ul>
      </section>
      {article.sections.map((section) => (
        <section key={section.heading}>
          <h2>{section.heading}</h2>
          {section.paragraphs.map((paragraph) => (
            <p key={paragraph}>{paragraph}</p>
          ))}
          {section.sources.map(cite)}
        </section>
      ))}
      {article.table && (
        <section>
          <h2 id="article-numbers">{t("numbers")}</h2>
          <div
            className="table-scroll"
            role="region"
            aria-labelledby="article-numbers"
            tabIndex={0}
          >
            <table>
              <thead>
                <tr>
                  <td />
                  {article.table.columns.map((column) => (
                    <th key={column} scope="col">
                      {column}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {article.table.rows.map(([label, ...values]) => (
                  <tr key={label}>
                    <th scope="row">{label}</th>
                    {values.map((value, index) => (
                      <td key={index}>{value}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {cite(article.table.source)}
        </section>
      )}
    </div>
  );
}
