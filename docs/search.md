# Search and Retrieval

## Goals
- Provide fast, accurate retrieval for local documents.
- Combine keyword and semantic search for better relevance.
- Keep indexing predictable and resilient across CPU and GPU systems.

## Indexing pipeline
1. Ingest document and normalize text.
2. Chunk content into consistent token ranges.
3. Generate embeddings using the local model.
4. Index raw text in Tantivy.
5. Store embeddings with metadata for semantic retrieval.

## Tantivy index design
- Fields: `title`, `body`, `source`, `tags`, `created_at`.
- Initially use a single index; support per-workspace indexes in Phase 4.
- Apply analyzer with basic tokenization and stop-word handling.

## Vector storage (sqlite-vec)
- Store embeddings in sqlite-vec virtual tables alongside chunk metadata.
- Use KNN queries for semantic retrieval.
- Tantivy handles full-text search; sqlite-vec handles vector search.

## Hybrid retrieval
- Run keyword and semantic retrieval in parallel.
- Merge results with a weighted scoring model.
- Use lightweight reranking based on recency and source reliability.

## Query flow
1. Parse the user query and generate query embedding.
2. Run keyword search (Tantivy) and vector search (sqlite-vec) in parallel.
3. Merge results using weighted scoring.
4. Rerank and return final results.

## Evaluation
- Maintain a small offline test set of queries and expected hits.
- Track retrieval latency and hit rate in DuckDB.
- Use a single score metric for regression testing in CI.
