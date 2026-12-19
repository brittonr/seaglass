    const DUCKDB_HEADER_BLOCK_BYTES: usize = 4096;
    const DUCKDB_HEADER_CHECKSUM_BYTES: usize = 8;
    const DUCKDB_MAIN_HEADER_BLOCK: usize = 0;
    const DUCKDB_MAIN_HEADER_VERSION_NUMBER_OFFSET: usize = 4;
    const DUCKDB_DATABASE_HEADER_BLOCKS: [usize; 2] = [1, 2];
    const DUCKDB_DATABASE_HEADER_COMPATIBILITY_OFFSET: usize = 48;
    const NEWER_STORAGE_VERSION_NUMBER: u64 = 9_999;
    const NEWER_STORAGE_COMPATIBILITY: u64 = 999;

    fn test_version_facts() -> LocalDuckDbVersionFacts {
        LocalDuckDbVersionFacts {
            library_version: "v1.5.5".to_string(),
            storage_version: "v1.0.0+".to_string(),
        }
    }

    fn bundled_library_version() -> String {
        duckdb::Connection::open_in_memory()
            .expect("open in-memory DuckDB")
            .version()
            .expect("query bundled DuckDB version")
    }

    fn file_storage_version(database_path: &std::path::Path) -> String {
        duckdb::Connection::open(database_path)
            .expect("reopen DuckDB database file")
            .query_row(
                "SELECT tags['storage_version'] FROM duckdb_databases() \
                 WHERE database_name = current_database()",
                [],
                |row| row.get(0),
            )
            .expect("query DuckDB storage version tag")
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::explicit_defaults,
            reason = "DuckDB Config exposes only Default construction; fixtures set storage compatibility explicitly"
        )
    )]
    fn seed_database_at(
        path: &std::path::Path,
        storage_version: LocalDuckDbStorageVersion,
        sql: &str,
    ) {
        let config = duckdb::Config::default()
            .with("storage_compatibility_version", storage_version.as_str())
            .expect("configure DuckDB storage version");
        let connection = duckdb::Connection::open_with_flags(path, config)
            .expect("open seed DuckDB database at storage version");
        connection.execute_batch(sql).expect("seed DuckDB database");
    }

    /// DuckDB's header-block checksum: XOR of each little-endian `u64` of the
    /// block body multiplied by a fixed odd constant, seeded with 5381.
    fn duckdb_header_checksum(block_body: &[u8]) -> u64 {
        const CHECKSUM_SEED: u64 = 5_381;
        const CHECKSUM_MULTIPLIER: u64 = 0xbf58_476d_1ce4_e5b9;
        block_body
            .as_chunks::<DUCKDB_HEADER_CHECKSUM_BYTES>()
            .0
            .iter()
            .fold(CHECKSUM_SEED, |checksum, word| {
                checksum ^ u64::from_le_bytes(*word).wrapping_mul(CHECKSUM_MULTIPLIER)
            })
    }

    struct DuckDbHeaderField {
        block: usize,
        offset_bytes: usize,
    }

    /// Overwrite one `u64` header field of a closed database file and refresh
    /// that header block's checksum, so DuckDB reads the forged value.
    fn forge_duckdb_header_field(
        database_path: &std::path::Path,
        field: DuckDbHeaderField,
        value: u64,
    ) {
        let mut bytes = std::fs::read(database_path).expect("read DuckDB database file");
        let block_start = field
            .block
            .checked_mul(DUCKDB_HEADER_BLOCK_BYTES)
            .expect("header block offset fits usize");
        let body_start = block_start
            .checked_add(DUCKDB_HEADER_CHECKSUM_BYTES)
            .expect("header body offset fits usize");
        let field_start = body_start
            .checked_add(field.offset_bytes)
            .expect("header field offset fits usize");
        let field_end = field_start
            .checked_add(DUCKDB_HEADER_CHECKSUM_BYTES)
            .expect("header field end fits usize");
        let block_end = block_start
            .checked_add(DUCKDB_HEADER_BLOCK_BYTES)
            .expect("header block end fits usize");
        assert!(block_end <= bytes.len(), "header block must fit the database file");
        assert!(field_end <= block_end, "header field must remain inside its checksummed block");
        bytes[field_start..field_end].copy_from_slice(&value.to_le_bytes());
        let checksum = duckdb_header_checksum(&bytes[body_start..block_end]);
        bytes[block_start..body_start].copy_from_slice(&checksum.to_le_bytes());
        std::fs::write(database_path, bytes).expect("write forged DuckDB database file");
    }