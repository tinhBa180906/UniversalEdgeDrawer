import os
from fastmcp import FastMCP
from google import genai

mcp = FastMCP("gemini-architect")
client = genai.Client(api_key=os.environ["GEMINI_API_KEY"])
@mcp.tool()
def ask_gemini_architect(question: str, code_context: str = "") -> str:
    """Gọi Gemini để review kiến trúc, phân tích bug hoặc lấy ý kiến thứ hai."""
    prompt = f"{question}\n\nCode/Log liên quan:\n{code_context}"
    res = client.models.generate_content(
        model="gemini-3.8-flash",
        contents=prompt,
    )
    return res.text

if __name__ == "__main__":
    mcp.run()