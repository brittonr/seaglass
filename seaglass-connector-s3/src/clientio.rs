#[cfg(feature = "object-store-s3-adapter")]
impl S3ObjectStoreClient for ObjectStoreS3Client {
    fn get_object(&self, target: S3ObjectTarget<'_>) -> RegistryResult<S3ObjectMaterial> {
        self.ensure_target("s3 source", target.into())?;
        let location = object_store::path::Path::from(target.key);
        let result = self
            .runtime
            .block_on(self.store.get(&location))
            .map_err(|error| local_endpoint_failed("s3 source", error))?;
        let etag = result.meta.e_tag.clone();
        let version = result.meta.version.clone();
        let bytes = self
            .runtime
            .block_on(result.bytes())
            .map_err(|error| local_endpoint_failed("s3 source", error))?;
        Ok(S3ObjectMaterial {
            bytes: bytes.to_vec(),
            etag,
            version,
        })
    }

    fn put_object(&self, request: S3ObjectWrite<'_>) -> RegistryResult<S3ObjectMaterial> {
        self.ensure_target("s3 sink", request.target.into())?;
        let location = object_store::path::Path::from(request.target.key);
        let mode = if request.is_create_new {
            object_store::PutMode::Create
        } else {
            object_store::PutMode::Overwrite
        };
        let result = self
            .runtime
            .block_on(self.store.put_opts(
                &location,
                request.bytes.to_vec().into(),
                object_store::PutOptions::from(mode),
            ))
            .map_err(|error| local_endpoint_failed("s3 sink", error))?;
        Ok(S3ObjectMaterial {
            bytes: Vec::new(),
            etag: result.e_tag,
            version: result.version,
        })
    }

    fn list_prefix_inventory(
        &self,
        query: S3PrefixInventoryQuery<'_>,
    ) -> RegistryResult<S3PrefixInventoryMaterial> {
        self.ensure_target("s3 inventory", query.into())?;
        let prefix_path = object_store::path::Path::from(query.prefix);
        let offset_path = query.continuation_after.map(object_store::path::Path::from);
        let requested_objects = usize::try_from(query.max_objects)
            .map_err(|error| local_endpoint_failed("s3 inventory", error))?;
        let inventory_window = requested_objects.saturating_add(1);
        let stream = match offset_path.as_ref() {
            Some(offset) => self.store.list_with_offset(Some(&prefix_path), offset),
            None => self.store.list(Some(&prefix_path)),
        };
        let metas = self
            .runtime
            .block_on(stream.take(inventory_window).try_collect::<Vec<_>>())
            .map_err(|error| local_endpoint_failed("s3 inventory", error))?;
        s3_prefix_inventory_from_meta(
            query.prefix,
            query.max_objects,
            query.continuation_after,
            metas,
        )
    }
}