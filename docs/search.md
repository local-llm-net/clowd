# Search and Retrieval

## Goals
- Provide fast, accurate retrieval for local documents.
- Combine keyword and semantic search for better relevance.
- Keep indexing predictable and resilient on CPU-only systems.

## Indexing pipeline
1. Ingest document and normalize text.
2. Chunk content into consistent token ranges.
3. Generate embeddings using the local model.
4. Index raw text in Tantivy.
5. Store embeddings with metadata for semantic retrieval.

## Tantivy index design
- Fields: `title`, `body`, `source`, `tags`, `created_at`.
- Use a separate index per workspace to keep sizes manageable.
- Apply analyzer with basic tokenization and stop-word handling.

## Embedding storage
- Store embeddings in SQLite with chunk metadata.
- Start with brute-force cosine similarity for small datasets.
- Introduce an in-memory ANN index later for large corpora.

## Hybrid retrieval
- Run keyword and semantic retrieval in parallel.
- Merge results with a weighted scoring model.
- Use lightweight reranking based on recency and source reliability.

## Query flow
1. Parse the user query.
2. Retrieve top-K from Tantivy.
3. Compute semantic similarity for top candidates.
4. Rerank and return final results.

## Evaluation
- Maintain a small offline test set of queries and expected hits.
- Track retrieval latency and hit rate in DuckDB.
- Use a single score metric for regression testing in CI.
