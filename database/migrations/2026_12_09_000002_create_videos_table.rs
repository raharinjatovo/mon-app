use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("videos", |table| {
            table.id();
            table.uuid("public_id").unique();
            table
                .foreign_id("user_id")
                .constrained()
                .restrict_on_delete();
            table.string("caption").length(300).nullable();
            table
                .enumeration("status", ["processing", "ready", "failed"])
                .default("processing");
            table.text("failure_reason").nullable();
            table.integer("duration_ms").nullable();
            table.integer("width").nullable();
            table.integer("height").nullable();
            table.big_integer("size_bytes");
            table.integer("like_count").default(0);
            table.integer("comment_count").default(0);
            table.timestamp("hidden_at").nullable();
            table.timestamp("deleted_at").nullable();
            table.timestamp("purged_at").nullable();
            table.timestamps();

            table.check("videos_like_count_check", col("like_count").ge(0));
            table.check("videos_comment_count_check", col("comment_count").ge(0));
            table.index(["status", "created_at", "id"]);
            table.index(["user_id", "created_at"]);
        })
        .await
}
