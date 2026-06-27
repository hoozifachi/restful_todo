use std::{
    collections::HashMap, fmt::format, mem::take, net::SocketAddr, ops::Mul, sync::{Arc, Mutex},
};

use axum::{Json, Router, extract::{Path, State}, http::StatusCode, response::IntoResponse, routing::{delete, get, post, put}};
use serde::{Deserialize, Serialize};
use tokio::{net::TcpListener, runtime::Id, task};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Task {
    id: Uuid,
    title: String,
    description: Option<String>,
    completed: bool,
}

#[derive(Debug, Deserialize)]
struct CreateTaskPayload {
    title: String,
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UpdateTaskPayload {
    title: Option<String>,
    description: Option<String>,
    completed: Option<bool>,
}

struct AppState {
    tasks: Mutex<HashMap<Uuid, Task>>,
}

#[derive(Debug, Serialize)]
enum ApiError {
    TaskNotFound,
    InternalServerError(String),
    InvalidInput(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let (status, error_message) = match self {
            ApiError::TaskNotFound => (StatusCode::NOT_FOUND, "Task not found".to_string()),
            ApiError::InternalServerError(msg) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Internal server error: {msg}"),
            ),
            ApiError::InvalidInput(msg) => {
                (StatusCode::BAD_REQUEST, format!("Invalid input: {msg}"))
            }
        };
        (status, Json(serde_json::json!({"message": error_message}))).into_response()
    }
}

async fn create_task(State(app_state): State<Arc<AppState>>, Json(payload): Json<CreateTaskPayload>) -> Result<(StatusCode, Json<Task>), ApiError> {
    let id = Uuid::new_v4();
    let new_task = Task {
        id,
        title: payload.title,
        description: payload.description,
        completed: false
    }

    let mut tasks = app_state.tasks.lock().map_err(|e| {
        ApiError::InternalServerError(format!("Failed to acquire lock: {e}"))
    })?;

    tasks.insert(id, new_task.clone());

    println!("Task created: {:?}", new_task);

    Ok((StatusCode::CREATED, Json(new_task)))
}

async fn get_all_tasks(State(app_state): State<Arc<AppState>) -> Result<Json<Vec<Task>>, ApiError>{
    let tasks = app_state.tasks.lock().map_err(|e| {
        ApiError::InternalServerError(format!("Failed to acquire lock: {e}"))
    })?;

    let tasks_list: Vec<Task> = tasks.values().cloned().collect();

    Ok(Json(tasks_list))
}

async fn get_task_by_id(State(app_state): State<Arc<AppState>, Path(id): Path<Uuid>) -> Result<Json<Task>, ApiError> {
    let tasks = app_state.tasks.lock().map_err(|e| {
        ApiError::InternalServerError(format!("Failed to acquire lock: {e}"))
    })?;

    let task = tasks.get(&id).cloned().ok_or(ApiError::TaskNotFound)?;

    Ok(Json(task))
}

async fn update_task(State(app_state): State<Arc<AppState>>, Path(Id): Path<Uuid>, Json(payload)    : Json< UpdateTaskPayload>) -> Result<Json<Task>, ApiError> {
    let mut tasks = app_state.tasks.lock().map_err(|e| {
        ApiError::InternalServerError(format!("Failed to acquire lock: {e}"))
    })?;

    let task = tasks.get_mut(&id).ok_or(ApiError::TaskNotFound)?;

    if let Some(title)  = payload.title {
        task.title = title;
    }

    if let Some(description) = payload.description {
        task.description = description;
    }

    if let Some(completed) = payload.completed {
        task.completed = completed;
    }

    println!("Task updated: {:?}", task);

    Ok(Json(task.clone()))
}

async fn delete_task(State(aap_state): State<Arc<AppState>>, Path(Id): Path<Uuid>) -> Result<StatusCode, ApiError> {
    let mut tasks = aap_state.tasks.lock().map_err(|e| {
        ApiError::InternalServerError(format("Failed to acquire lock: {e}"))
    })?;

    if tasks.remove(&id).is_some() {
        println!("Task deleted: {id}");
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::TaskNotFound)
    }
}

#[tokio::main]
async fn main() {
    let app_state = Arc::new(AppState {
        tasks: Mutex::new(HashMap::new())
    });

    let app = Router::new()
    .route("/tasks", post(create_task))
    .route("/tasks", get(get_all_tasks))
    .route("/tasks/{id}", get(get_task_by_id))
    .route("/tasks/{id}", put(update_task))
    .route("/tasks/{id}", delete(delete_task))
    .with_state(app_state);

    let addr = SocketAddr::from(([0,0,0,0], 3000));
    println!("listening on {addr}");

    let listener = TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}