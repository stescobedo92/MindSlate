namespace ReadingList;

/// <summary>Keep a local collection of reading notes.</summary>
public sealed class Catalog
{
    private readonly List<Book> books = [];

    public int Count => books.Count;

    public void Add(string title, string category)
    {
        var book = new Book(title, category);
        books.Add(book);
    }

    public IEnumerable<Book> InCategory(string category)
    {
        return books
            .Where(book => book.Category == category)
            .OrderBy(book => book.Title);
    }
}
