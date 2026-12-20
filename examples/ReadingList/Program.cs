using ReadingList;

var catalog = new Catalog();
catalog.Add("Mapping the coast", "Travel");
catalog.Add("The night sky", "Science");
catalog.Add("A field guide", "Science");

foreach (var book in catalog.InCategory("Science"))
{
    Console.WriteLine(book.Title);
}
