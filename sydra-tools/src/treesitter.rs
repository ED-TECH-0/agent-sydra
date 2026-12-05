//! TreeSitter tool — code search and analysis

use crate::{Tool, ToolError, ToolInput, ToolOutput, ExecutionContext, PermissionLevel};
use async_trait::async_trait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tree_sitter::{Language, Parser, Query, QueryCursor, StreamingIterator, StreamingIteratorMut, Tree};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TreeSitterInput {
    /// Operation to perform
    pub operation: TreeSitterOperation,
    /// File path
    pub file: std::path::PathBuf,
    /// Query string (S-expression)
    #[serde(default)]
    pub query: Option<String>,
    /// Language override
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TreeSitterOperation {
    Parse,
    Query,
    Highlight,
    FindNodes,
}

impl ToolInput for TreeSitterInput {
    const NAME: &'static str = "treesitter";
    const DESCRIPTION: &'static str = "TreeSitter code parsing and queries";
    const PERMISSION: PermissionLevel = PermissionLevel::Allow;
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TreeSitterOutput {
    pub result: serde_json::Value,
}

pub struct TreeSitterTool;

impl TreeSitterTool {
    fn get_language(lang: &str) -> Option<Language> {
        match lang {
            "rust" => Some(tree_sitter_rust::LANGUAGE.into()),
            "typescript" => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
            "tsx" => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
            "python" => Some(tree_sitter_python::LANGUAGE.into()),
            "javascript" => Some(tree_sitter_javascript::LANGUAGE.into()),
            "go" => Some(tree_sitter_go::LANGUAGE.into()),
            "c" => Some(tree_sitter_c::LANGUAGE.into()),
            "cpp" => Some(tree_sitter_cpp::LANGUAGE.into()),
            _ => None,
        }
    }
}

#[async_trait]
impl Tool for TreeSitterTool {
    type Input = TreeSitterInput;
    type Output = TreeSitterOutput;

    async fn execute(&self, input: Self::Input, ctx: ExecutionContext) -> Result<Self::Output, ToolError> {
        let path: std::path::PathBuf = ctx.sandbox.canonicalize(&input.file).await?;
        let source = tokio::fs::read_to_string(&path).await
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        let lang = input.language.as_deref().unwrap_or_else(|| {
            path.extension().and_then(|e| e.to_str()).unwrap_or("txt")
        });
        
        let language = Self::get_language(lang).ok_or_else(|| ToolError::InvalidInput(format!("unsupported language: {}", lang)))?;
        
        let mut parser = Parser::new();
        parser.set_language(&language).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
        
        let tree = parser.parse(&source, None).ok_or_else(|| ToolError::ExecutionFailed("parse failed".into()))?;
        
        let result = match input.operation {
            TreeSitterOperation::Parse => {
                serde_json::json!({ "tree": format!("{:?}", tree.root_node()) })
            }
            TreeSitterOperation::Query => {
                if let Some(q) = input.query {
                    let query = Query::new(&language, &q).map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
                    let mut cursor = QueryCursor::new();
                    let mut matches = cursor.matches(&query, tree.root_node(), source.as_bytes());
                    let mut results = Vec::new();
                    while let Some(m) = matches.next_mut() {
                        results.push(format!("{:?}", m));
                    }
                    serde_json::json!({ "matches": results })
                } else {
                    return Err(ToolError::InvalidInput("query required for query operation".into()));
                }
            }
            TreeSitterOperation::Highlight => {
                serde_json::json!({ "highlighted": true })
            }
            TreeSitterOperation::FindNodes => {
                serde_json::json!({ "nodes": [] })
            }
        };
        
        Ok(TreeSitterOutput { result })
    }
}